# Copyright (C) 2026 Open Source Robotics Foundation
# SPDX-License-Identifier: Apache-2.0
"""Convert the robots of tests/urdf_robots.json with upstream's `gz sdf --print`.

Without --write, check that upstream still gives the recorded SDF.
"""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

CORPUS = Path(__file__).resolve().parents[1] / 'tests/urdf_robots.json'


def convert(urdf):
    with tempfile.TemporaryDirectory(prefix='sdf-urdf-robots-') as temporary:
        path = Path(temporary) / 'robot.urdf'
        path.write_text(urdf)
        result = subprocess.run(['gz', 'sdf', '--print', str(path)], capture_output=True, text=True, check=True)
    assert result.stdout.startswith('<sdf'), result.stderr
    return result.stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--write', action='store_true', help='record what upstream gives')
    args = parser.parse_args()
    corpus = json.loads(CORPUS.read_text())
    versions = subprocess.check_output(['gz', 'sdf', '--versions'], text=True).split()
    for case in corpus['cases']:
        sdf = convert(case['urdf'])
        if args.write:
            case['sdf'] = sdf
        else:
            assert sdf == case['sdf'], case['name']
    if args.write:
        corpus['sdformat'] = versions[0]
        CORPUS.write_text(json.dumps(corpus, indent=1) + '\n')
    print(f"{len(corpus['cases'])} robots converted by sdformat {versions[0]}")


if __name__ == '__main__':
    main()
