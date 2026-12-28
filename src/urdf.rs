// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
//! URDF admission and conversion; resource and runtime work stay external.
mod extension;
mod lump;
mod robot;
mod write;
use crate::xml::{Document, Node};
use crate::{Diagnostic, ErrorCode, NoResources, Sdf, Source};
use extension::Extensions;
use robot::Robot;
use std::collections::BTreeSet;

/// Converted SDF and distinct immutable input/conversion snapshots.
#[derive(Debug)]
pub struct UrdfImport {
    pub sdf: Sdf,
    original_source: Source,
    original_xml: String,
    converted_source: Source,
    converted_xml: String,
}
impl UrdfImport {
    pub fn original_source(&self) -> &Source {
        &self.original_source
    }
    pub fn original_xml(&self) -> &str {
        &self.original_xml
    }
    pub fn converted_source(&self) -> &Source {
        &self.converted_source
    }
    pub fn converted_xml(&self) -> &str {
        &self.converted_xml
    }
}
fn source(node: Node<'_, '_>, uri: &str) -> Source {
    let position = node.position();
    Source {
        uri: uri.into(),
        line: position.row,
        column: position.col,
    }
}
fn error(node: Node<'_, '_>, uri: &str, code: ErrorCode, message: &str) -> Diagnostic {
    Diagnostic {
        code,
        source: source(node, uri),
        message: message.into(),
    }
}
fn child<'a, 'i>(node: Node<'a, 'i>, tag: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.has_tag_name(tag))
}
fn allowed(
    node: Node<'_, '_>,
    uri: &str,
    tags: &[&str],
    attrs: &[&str],
    repeated: &[&str],
) -> Result<(), Diagnostic> {
    for attr in node.attributes() {
        if !attrs.contains(&attr.name()) {
            return Err(error(
                node,
                uri,
                ErrorCode::Unsupported,
                "unsupported URDF attribute",
            ));
        }
    }
    let mut seen = BTreeSet::new();
    for value in node.children() {
        let name = value.tag_name().name();
        if !tags.contains(&name) {
            return Err(error(
                value,
                uri,
                ErrorCode::Unsupported,
                "unsupported URDF element",
            ));
        }
        if !repeated.contains(&name) && !seen.insert(name) {
            return Err(error(
                value,
                uri,
                ErrorCode::InvalidValue,
                "duplicate URDF element",
            ));
        }
    }
    Ok(())
}
fn required<'a>(node: Node<'a, '_>, uri: &str, name: &str) -> Result<&'a str, Diagnostic> {
    node.attribute(name)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            error(
                node,
                uri,
                ErrorCode::Missing,
                "required URDF attribute is missing",
            )
        })
}
fn numeric(
    node: Node<'_, '_>,
    uri: &str,
    attr: &str,
    count: usize,
) -> Result<Vec<f64>, Diagnostic> {
    let raw = required(node, uri, attr)?;
    // Native urdfdom splits vectors on spaces and requires whole scalar tokens.
    let words: Vec<_> = if count == 1 {
        vec![raw]
    } else {
        raw.split(' ').filter(|s| !s.is_empty()).collect()
    };
    let values = words
        .iter()
        .map(|s| {
            s.trim_start_matches(|c: char| c.is_ascii_whitespace())
                .parse::<f64>()
        })
        .collect::<Result<Vec<_>, _>>();
    match values {
        Ok(values) if values.len() == count && values.iter().all(|v| v.is_finite()) => Ok(values),
        _ => Err(error(
            node,
            uri,
            ErrorCode::InvalidValue,
            "invalid finite URDF numeric attribute",
        )),
    }
}
/// Import a robot without IO: a tree of links and continuous, revolute, prismatic and
/// fixed joints. Links on fixed joints merge into their parents, as upstream does it.
/// The SDF view uses an explicit generated URI; original bytes remain separate.
pub fn load_urdf_str(xml: &str, uri: &str) -> Result<UrdfImport, Diagnostic> {
    let doc = Document::parse(xml).map_err(|e| Diagnostic {
        code: e.code,
        source: Source {
            uri: uri.into(),
            line: e.pos().row,
            column: e.pos().col,
        },
        message: e.to_string(),
    })?;
    let root = doc.root_element();
    let mut robot = Robot::read(root, uri)?;
    let mut extensions = Extensions::read(root, xml, &robot, uri)?;
    lump::reduce(&mut robot, &mut extensions);
    let original_source = source(root, uri);
    let converted = write::model(&robot, &extensions, uri)?;
    let converted_uri = format!("generated:urdf-to-sdf:{uri}");
    let sdf =
        crate::load_str(&converted.xml, &converted_uri, &NoResources).map_err(|e| Diagnostic {
            source: source(converted.origin(&e.source), uri),
            message: format!("URDF-to-SDF validation failed: {}", e.message),
            ..e
        })?;
    Ok(UrdfImport {
        sdf,
        original_source,
        original_xml: xml.into(),
        converted_source: Source {
            uri: converted_uri,
            line: 1,
            column: 1,
        },
        converted_xml: converted.xml,
    })
}
