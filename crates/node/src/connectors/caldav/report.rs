//! A complete calendar-query response. Only a successfully parsed DAV
//! multistatus with no responses establishes that the calendar is empty.
use std::collections::BTreeSet;
use xml::reader::{ParserConfig, XmlEvent};

use super::{ics, Work};

const DAV: &str = "DAV:";
const CAL: &str = "urn:ietf:params:xml:ns:caldav";

#[derive(Clone, Copy)]
enum Tag {
    Report,
    Resource,
    Href,
    Properties,
    Prop,
    Data,
    Status,
    Description,
    Etag,
}

#[derive(Default)]
struct Resource {
    href: Option<String>,
    data: Option<String>,
}

#[derive(Default)]
struct Properties {
    prop: bool,
    ok: bool,
}

/// A response must identify a distinct resource with calendar data.
/// Every property group needs an affirmative status. Never infer success
/// from a 207 or from finding some valid calendar text in a broken report.
pub(super) fn calendar_data(text: &str, work: &mut Work<'_>) -> Option<Vec<String>> {
    use Tag::*;
    if text.len() > ics::MAX_ICS_BYTES || text.contains("<!DOCTYPE") {
        return None;
    }
    let reader = ParserConfig::new()
        .allow_multiple_root_elements(false)
        .max_attributes(64)
        .max_name_length(512)
        .max_attribute_length(4096)
        .max_data_length(ics::MAX_ICS_BYTES)
        .create_reader(text.as_bytes());
    let mut path = Vec::new();
    let mut output = Vec::new();
    let mut hrefs = BTreeSet::new();
    let mut resource = self::Resource::default();
    let mut props = self::Properties::default();
    let mut value = String::new();
    let mut complete = false;
    for event in reader {
        if !work.take(1) {
            return None;
        }
        match event.ok()? {
            XmlEvent::StartDocument { encoding, .. } => {
                if !encoding.eq_ignore_ascii_case("utf-8") {
                    return None;
                }
            }
            XmlEvent::StartElement { name, .. } => {
                let tag = match (
                    path.last(),
                    name.namespace.as_deref()?,
                    name.local_name.as_str(),
                ) {
                    (None, DAV, "multistatus") if !complete => Report,
                    (Some(Report), DAV, "response") => Resource,
                    (Some(Resource), DAV, "href") => Href,
                    (Some(Resource), DAV, "propstat") => Properties,
                    (Some(Properties), DAV, "prop") if !props.prop => {
                        props.prop = true;
                        Prop
                    }
                    (Some(Properties), DAV, "status") if !props.ok => Status,
                    (Some(Prop), CAL, "calendar-data") => Data,
                    (Some(Prop), DAV, "getetag") => Etag,
                    (Some(Report | Resource | Properties), DAV, "responsedescription") => {
                        Description
                    }
                    _ => return None,
                };
                value.clear();
                path.push(tag);
            }
            XmlEvent::Characters(s) | XmlEvent::CData(s) | XmlEvent::Whitespace(s) => {
                match path.last() {
                    Some(Data | Href | Status) => value.push_str(&s),
                    Some(Description | Etag) => {}
                    _ if !s.trim().is_empty() => return None,
                    _ => {}
                }
            }
            XmlEvent::EndElement { .. } => {
                match path.pop()? {
                    Report => complete = true,
                    Resource => {
                        if output.len() >= ics::MAX_PARSED_EVENTS
                            || !hrefs.insert(resource.href.take()?)
                        {
                            return None;
                        }
                        output.push(resource.data.take()?);
                    }
                    Href if !value.trim().is_empty() && resource.href.is_none() => {
                        resource.href = Some(value.trim().to_owned());
                    }
                    Data if !value.trim().is_empty() && resource.data.is_none() => {
                        resource.data = Some(std::mem::take(&mut value));
                    }
                    Status => {
                        let mut words = value.split_ascii_whitespace();
                        if !matches!(
                            words.next()?,
                            "HTTP/1.0" | "HTTP/1.1" | "HTTP/2" | "HTTP/2.0" | "HTTP/3"
                        ) || words.next()? != "200"
                        {
                            return None;
                        }
                        props.ok = true;
                    }
                    Properties if props.prop && props.ok => props = self::Properties::default(),
                    Prop | Etag | Description => {}
                    _ => return None,
                }
                value.clear();
            }
            XmlEvent::EndDocument if complete && path.is_empty() => return Some(output),
            XmlEvent::Comment(_) | XmlEvent::ProcessingInstruction { .. } => {}
            _ => return None,
        }
    }
    None
}
