#!/usr/bin/env python3
# Copyright (C) 2026 Open Source Robotics Foundation
# SPDX-License-Identifier: Apache-2.0
"""Compare four supported include additions with the existing pinned native SDK."""
import argparse
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess

from verify import isolated_git_context
from world_scene_reference import PIN, digest, linkage

ROOT = Path(__file__).resolve().parents[1]


def retained_run(output, label, command, *, env, timeout, input=None):
    def retain(code, stdout, stderr, timed_out):
        stdout, stderr = stdout or b'', stderr or b''
        (output / (label + '.stdout')).write_bytes(stdout)
        (output / (label + '.stderr')).write_bytes(stderr)
        (output / (label + '.command-result.json')).write_text(json.dumps({
            'argv': command, 'returncode': code, 'stdout_bytes': len(stdout),
            'stderr_bytes': len(stderr), 'timed_out': timed_out}, indent=2) + '\n')
    try:
        result = subprocess.run(command, input=input, capture_output=True, env=env, timeout=timeout)
    except subprocess.TimeoutExpired as error:
        retain(None, error.stdout, error.stderr, True)
        raise
    retain(result.returncode, result.stdout, result.stderr, False)
    return result


def text(value):
    return '' if value == '-' else bytes.fromhex(value).decode()


def observe(raw):
    result = {'sensors': []}
    requests = []
    for line in raw.splitlines():
        words = line.split()
        if words[0] == 'REQUEST':
            assert len(words) == 2
            requests.append(text(words[1]))
        elif words[0] == 'MODEL':
            assert len(words) == 4 and 'name' not in result
            result.update(name=text(words[1]), links=int(words[2]), joints=int(words[3]))
        elif words[0] == 'SENSOR':
            assert len(words) == 8
            values = dict(zip(['link', 'name', 'kind', 'topic', 'frame', 'custom_type'],
                              map(text, words[1:7])))
            values.update(rate=float(words[7]), payload={})
            result['sensors'].append(values)
        elif words[0] == 'POSE':
            assert len(words) == 8 and 'pose' not in result['sensors'][-1]
            result['sensors'][-1]['pose'] = list(map(float, words[1:]))
        elif words[0] == 'VALUE':
            assert len(words) == 3
            key = text(words[1])
            assert key not in result['sensors'][-1]['payload']
            result['sensors'][-1]['payload'][key] = text(words[2]).strip()
        elif words[0] == 'WORLD_POSITION':
            assert len(words) == 4 and 'resolved_position' not in result['sensors'][-1]
            result['sensors'][-1]['resolved_position'] = list(map(float, words[1:]))
        else:
            raise AssertionError(line)
    return result, requests


def compare(actual, expected, tolerance):
    assert actual.keys() == expected.keys()
    assert {k: v for k, v in actual.items() if k != 'sensors'} == {
        k: v for k, v in expected.items() if k != 'sensors'}
    assert len(actual['sensors']) == len(expected['sensors'])
    for measured, oracle in zip(actual['sensors'], expected['sensors']):
        assert measured.keys() == oracle.keys()
        assert {k: v for k, v in measured.items() if k not in ['pose', 'resolved_position']} == {
            k: v for k, v in oracle.items() if k not in ['pose', 'resolved_position']}
        assert len(measured['pose']) == len(oracle['pose']) == 7
        assert all(abs(a - b) <= tolerance for a, b in zip(measured['pose'], oracle['pose']))
        assert len(measured['resolved_position']) == len(oracle['resolved_position']) == 3
        assert all(abs(a - b) <= tolerance for a, b in zip(
            measured['resolved_position'], oracle['resolved_position']))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('upstream', type=Path)
    parser.add_argument('--output', type=Path, default=Path('artifacts/include-sensor-native'))
    parser.add_argument('--urdf-libdir', type=Path,
                        default=Path('/opt/ros/jazzy/lib/x86_64-linux-gnu'))
    args = parser.parse_args()
    upstream = args.upstream.resolve()
    data_path = ROOT / 'tests/include_sensor_injection_native_cases.json'
    data = json.loads(data_path.read_text())
    assert len(data['cases']) == 4 and data['pose_tolerance'] == 1e-12
    expected_sdk = json.loads((ROOT / 'reference/surface-xml.json').read_text())
    math_proof = json.loads((ROOT / 'reference/include-lights.json').read_text())
    with isolated_git_context(ROOT):
        assert subprocess.check_output(['git', '-C', str(upstream), 'rev-parse', 'HEAD'],
                                       text=True, timeout=10).strip() == PIN
        subprocess.run(['git', '-C', str(upstream), 'diff', '--quiet', PIN, '--'],
                       check=True, timeout=10)
    env = dict(os.environ)
    for name in ['LD_PRELOAD', 'LD_AUDIT', 'LD_LIBRARY_PATH', 'SDF_PATH']:
        env.pop(name, None)
    def pkg(variable):
        return Path(subprocess.check_output(['pkg-config', '--variable=' + variable, 'sdformat'],
                                           env=env, text=True, timeout=10).strip()).resolve()
    libdir, includedir = pkg('libdir'), pkg('includedir')
    env['LD_LIBRARY_PATH'] = str(libdir) + ':' + str(args.urdf_libdir.resolve())
    library = (libdir / 'libsdformat.so').resolve()
    assert digest(library) == digest(upstream / 'build/lib' / library.name)
    sources = ['src/parser.cc', 'src/ParamPassing.cc', 'src/Model.cc', 'src/Link.cc',
               'src/Sensor.cc', 'src/Element.cc', 'src/SemanticPose.cc',
               'src/FrameSemantics.cc', 'src/ScopedGraph.hh', 'test/integration/param_passing.cc']
    headers = ['Root', 'World', 'Model', 'Link', 'Sensor', 'Element', 'Param', 'ParserConfig', 'SemanticPose', 'Error']
    protected = [Path(__file__), data_path, ROOT / 'tests/include_sensor_injection_reference.cc',
                 ROOT / 'tests/include_sensor_injection.rs', ROOT / 'tools/world_scene_reference.py',
                 ROOT / 'tools/verify.py', ROOT / 'reference/surface-xml.json',
                 ROOT / 'reference/include-lights.json', library]
    for name in sources:
        path = upstream / name
        with isolated_git_context(ROOT):
            body = subprocess.check_output(['git', '-C', str(upstream), 'show', PIN + ':' + name],
                                           timeout=10)
        assert body == path.read_bytes(), name
        protected.append(path)
    for name in headers:
        header = includedir / 'sdf' / (name + '.hh')
        assert digest(header) == digest(upstream / 'include/sdf' / (name + '.hh'))
        protected.extend([header, upstream / 'include/sdf' / (name + '.hh')])
    prefix = pkg('prefix')
    for version in [6, 12]:
        for name in ['root', 'world', 'model', 'link', 'sensor']:
            relative = f'1.{version}/{name}.sdf'
            installed = prefix / 'share/sdformat' / relative
            assert digest(installed) == digest(upstream / 'sdf' / relative)
            protected.extend([installed, upstream / 'sdf' / relative])
    math = upstream.parent / 'gz-math'
    with isolated_git_context(ROOT):
        assert subprocess.check_output(['git', '-C', str(math), 'rev-parse', 'HEAD'],
                                       text=True, timeout=10).strip() == math_proof['math_upstream_sha']
    math_include = Path(subprocess.check_output(['pkg-config', '--variable=includedir', 'gz-math'],
                                              env=env, text=True, timeout=10).strip()).resolve()
    for relative, expected in math_proof['math_headers'].items():
        installed = math_include / relative.removeprefix('include/')
        assert digest(installed) == digest(math / relative) == expected
        protected.extend([installed, math / relative])
    for row in data['cases']:
        for key in ['fixture', 'resource_fixture']:
            if key in row:
                protected.append(ROOT / row[key])
    compiler = Path(shutil.which('c++')).resolve()
    protected.append(compiler)
    before = {str(path): digest(path) for path in protected}
    output = ROOT / args.output
    output.mkdir(parents=True, exist_ok=False)
    flags = shlex.split(subprocess.check_output(['pkg-config', '--cflags', '--libs', 'sdformat'],
                                              env=env, text=True, timeout=10))
    binary = output / 'reference'
    command = [str(compiler), '-std=c++17', '-Wall', '-Wextra', '-Werror',
               str(ROOT / 'tests/include_sensor_injection_reference.cc'), *flags,
               '-Wl,--disable-new-dtags', '-Wl,-rpath,' + str(libdir), '-o', str(binary)]
    compiled = retained_run(output, 'compile', command, env=env, timeout=60)
    assert compiled.returncode == 0
    libraries = linkage(binary, env)
    assert libraries == expected_sdk['libraries']
    observations = []
    for row in data['cases']:
        xml = (ROOT / row['fixture']).read_bytes() if 'fixture' in row else row['xml'].encode()
        resource = output / (row['id'] + '-resource.sdf')
        resource.write_bytes((ROOT / row['resource_fixture']).read_bytes()
                             if 'resource_fixture' in row else row['resource_xml'].encode())
        case_command = [str(binary), str(resource), row['model'], row['selected_sensor'], row['uri']]
        run = retained_run(output, row['id'], case_command, input=xml, env=env, timeout=10)
        assert run.returncode == 0 and len(run.stdout) <= 64 * 1024 and len(run.stderr) <= 1024 * 1024
        actual, requests = observe(run.stdout.decode())
        assert requests == [row['uri']], requests
        compare(actual, row['expected'], data['pose_tolerance'])
        observations.append({'id': row['id'], 'exit': run.returncode, 'actual': actual})
    assert before == {name: digest(Path(name)) for name in before}
    assert linkage(binary, env) == libraries
    (output / 'result.json').write_text(json.dumps({
        'native_revision': PIN, 'command': command, 'inputs': before,
        'binary_sha256': digest(binary), 'libraries': libraries,
        'observations': observations, 'scope': 'four supported accepted include additions only',
        'original_ParamPassing_retired': False}, indent=2) + '\n')
    print('Four native supported-subset include observations match the shared Rust Source oracles')


if __name__ == '__main__':
    main()
