// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
#include <sdf/Element.hh>
#include <sdf/Error.hh>
#include <sdf/Link.hh>
#include <sdf/Model.hh>
#include <sdf/ParserConfig.hh>
#include <sdf/Root.hh>
#include <sdf/Sensor.hh>
#include <sdf/SemanticPose.hh>
#include <sdf/World.hh>
#include <iomanip>
#include <iostream>
#include <iterator>
#include <map>
#include <string>

void text(const std::string &_value)
{
  if (_value.empty()) { std::cout << '-'; return; }
  const char *digits = "0123456789abcdef";
  for (unsigned char c : _value)
    std::cout << digits[c >> 4] << digits[c & 15];
}
void value(const std::string &_path, const std::string &_value)
{
  std::cout << "VALUE "; text(_path); std::cout << ' '; text(_value);
  std::cout << '\n';
}
void payload(const sdf::ElementPtr &_element, const std::string &_path)
{
  for (size_t i = 0; i < _element->GetAttributeCount(); ++i)
  {
    const auto attribute = _element->GetAttribute(static_cast<unsigned int>(i));
    value(_path + "/@" + attribute->GetKey(), attribute->GetAsString());
  }
  std::map<std::string, size_t> counts;
  auto child = _element->GetFirstElement();
  if (!child)
    value(_path, _element->GetValue() ? _element->GetValue()->GetAsString() : "");
  for (; child; child = child->GetNextElement())
  {
    const auto name = child->GetName();
    payload(child, _path + '/' + name + '[' + std::to_string(counts[name]++) + ']');
  }
}
bool failed(const sdf::Errors &_errors, const std::string &_context)
{
  for (const auto &error : _errors) std::cerr << _context << ": " << error << '\n';
  return !_errors.empty();
}
int main(int argc, char **argv)
{
  if (argc != 5) return 2;
  sdf::ParserConfig config;
  config.SetFindCallback([&](const std::string &uri) {
    std::cout << "REQUEST "; text(uri); std::cout << '\n';
    return uri == argv[4] ? std::string(argv[1]) : std::string();
  });
  const std::string xml{std::istreambuf_iterator<char>(std::cin), {}};
  sdf::Root root;
  const auto errors = root.LoadSdfString(xml, config);
  if (failed(errors, "Root::LoadSdfString")) return 1;
  const auto *world = root.WorldByIndex(0);
  const auto *model = world ? world->ModelByName(argv[2]) : nullptr;
  if (!model) return 3;
  std::cout << std::setprecision(17) << "MODEL "; text(model->Name());
  std::cout << ' ' << model->LinkCount() << ' ' << model->JointCount() << '\n';
  size_t selected = 0;
  for (uint64_t i = 0; i < model->LinkCount(); ++i)
  {
    const auto *link = model->LinkByIndex(i);
    for (uint64_t j = 0; j < link->SensorCount(); ++j)
    {
      const auto *sensor = link->SensorByIndex(j);
      if (sensor->Name() != argv[3]) continue;
      ++selected;
      std::cout << "SENSOR "; text(link->Name()); std::cout << ' ';
      text(sensor->Name()); std::cout << ' '; text(sensor->TypeStr());
      std::cout << ' '; text(sensor->Topic()); std::cout << ' '; text(sensor->FrameId());
      const auto type = sensor->Element()->GetAttribute("gz:type");
      if (!type) return 4;
      std::cout << ' '; text(type->GetAsString());
      std::cout << ' ' << sensor->UpdateRate() << '\n';
      const auto pose = sensor->RawPose();
      std::cout << "POSE";
      for (double n : {pose.Pos().X(), pose.Pos().Y(), pose.Pos().Z(),
          pose.Rot().X(), pose.Rot().Y(), pose.Rot().Z(), pose.Rot().W()})
        std::cout << ' ' << n;
      std::cout << '\n';
      // A Sensor's graph is model-scoped. Resolve its model-local pose first;
      // the Model's separate parent graph supplies the actual world transform,
      // including include placement correction. No world name is guessed.
      gz::math::Pose3d sensorInModel;
      gz::math::Pose3d modelInWorld;
      const auto owner = model->Name() + "::" + link->Name() + "::" + sensor->Name();
      if (failed(sensor->SemanticPose().Resolve(sensorInModel, "__model__"),
                 owner + " sensor-to-model")) return 7;
      if (failed(model->SemanticPose().Resolve(modelInWorld),
                 owner + " model-to-parent-world")) return 7;
      const auto resolved = modelInWorld * sensorInModel;
      std::cout << "WORLD_POSITION " << resolved.Pos().X() << ' '
                << resolved.Pos().Y() << ' ' << resolved.Pos().Z() << '\n';
      const auto dvl = sensor->Element()->FindElement("gz:dvl");
      if (!dvl) return 5;
      payload(dvl, "gz:dvl[0]");
    }
  }
  return selected ? 0 : 6;
}
