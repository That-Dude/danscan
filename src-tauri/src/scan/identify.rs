//! Turns mDNS service records into device names and models.

#[derive(Debug, PartialEq)]
pub struct Model {
    pub name: String,
    /// Reported by a service dedicated to describing the hardware, so it
    /// replaces a model guessed from another service.
    pub is_specific: bool,
}

/// The name a person gave the device, for services where the instance name is one.
pub fn friendly_name<'a>(
    kind: &str,
    instance: &str,
    property: impl Fn(&str) -> Option<&'a str>,
) -> Option<String> {
    let name = match kind {
        // The instance is "<MAC>@<name>".
        "_raop" => instance.split_once('@')?.1,
        // The instance is an opaque id; the name is a property.
        "_googlecast" => property("fn")?,
        "_airplay" | "_device-info" | "_smb" | "_afpovertcp" | "_rfb" | "_companion-link"
        | "_ipp" | "_ipps" | "_printer" | "_pdl-datastream" | "_scanner" | "_hap" => instance,
        _ => return None,
    };
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

pub fn model<'a>(kind: &str, property: impl Fn(&str) -> Option<&'a str>) -> Option<Model> {
    let key = match kind {
        "_device-info" | "_airplay" => "model",
        "_raop" => "am",
        "_googlecast" | "_hap" => "md",
        "_companion-link" => "rpMd",
        "_ipp" | "_ipps" | "_printer" | "_pdl-datastream" | "_scanner" => "ty",
        _ => return None,
    };
    let raw = property(key)?.trim();
    (!raw.is_empty()).then(|| Model {
        name: marketing_name(raw).unwrap_or(raw).to_owned(),
        is_specific: matches!(kind, "_device-info" | "_airplay"),
    })
}

/// Apple identifiers that are common on a LAN. Others are shown as reported.
fn marketing_name(model: &str) -> Option<&'static str> {
    Some(match model {
        "AppleTV2,1" => "Apple TV (2nd generation)",
        "AppleTV3,1" | "AppleTV3,2" => "Apple TV (3rd generation)",
        "AppleTV5,3" => "Apple TV HD",
        "AppleTV6,2" => "Apple TV 4K (1st generation)",
        "AppleTV11,1" => "Apple TV 4K (2nd generation)",
        "AppleTV14,1" => "Apple TV 4K (3rd generation)",
        "AudioAccessory1,1" | "AudioAccessory1,2" => "HomePod (1st generation)",
        "AudioAccessory5,1" => "HomePod mini",
        "AudioAccessory6,1" => "HomePod (2nd generation)",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_models() {
        assert_eq!(friendly_name("_raop", "001122AABBCC@Lounge", |_| None).unwrap(), "Lounge");
        assert_eq!(friendly_name("_http", "whatever", |_| None), None);
        let model = model("_airplay", |k| (k == "model").then_some("AppleTV3,2")).unwrap();
        assert_eq!(model.name, "Apple TV (3rd generation)");
    }
}
