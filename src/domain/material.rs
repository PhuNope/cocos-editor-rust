//! Editable projection of the Camera V2 cc.Material subset. Retain the
//! complete JSON document so an edit cannot discard unrelated metadata.
use super::{Color, Value};
use serde_json::{Value as Json, json};

const MAX_BYTES: usize = 64 * 1024;

#[derive(Clone)]
pub struct Material {
    raw: Json,
    pub technique: u64,
    pub effect: String,
    pub passes: Vec<Vec<Field>>,
}

#[derive(Clone)]
pub struct Field {
    pub name: String,
    pub value: Value,
}

fn uuid(value: &Json) -> Result<String, String> {
    value.as_str().filter(|id| id.len() == 36 && id.bytes().enumerate().all(|(i, c)| {
        if matches!(i, 8 | 13 | 18 | 23) { c == b'-' }
        else { c.is_ascii_digit() || matches!(c, b'a'..=b'f') }
    })).map(str::to_owned).ok_or_else(|| "Invalid Material reference".into())
}

impl Material {
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() > MAX_BYTES { return Err("Material exceeds 64 KiB".into()); }
        let raw: Json = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if raw["__type__"] != "cc.Material" { return Err("Expected cc.Material".into()); }
        let effect = uuid(&raw["_effectAsset"]["__uuid__"])?;
        let technique = raw["_techIdx"].as_u64().filter(|n| *n < 16).ok_or("Invalid technique")?;
        let props = raw["_props"].as_array().filter(|p| (1..=16).contains(&p.len()))
            .ok_or("Expected 1 to 16 Material passes")?;
        let defines = raw.get("_defines").map(|d| d.as_array().filter(|a| a.len() == props.len())
            .ok_or("Define count must match pass count")).transpose()?;
        let mut passes = Vec::new();
        for (i, prop) in props.iter().enumerate() {
            let color = &prop["mainColor"];
            if color["__type__"] != "cc.Color" { return Err(format!("Pass {i} needs mainColor")); }
            let rgba: Color = serde_json::from_value(color.clone()).map_err(|_| "Invalid RGBA8 mainColor")?;
            let mut fields = vec![Field { name: "mainColor".into(), value: Value::Color(rgba) }];
            if let Some(texture) = prop.get("detailTexture") {
                if texture["__expectedType__"] != "cc.Texture2D" { return Err("Expected cc.Texture2D".into()); }
                fields.push(Field { name: "detailTexture".into(),
                    value: Value::Asset(Some(uuid(&texture["__uuid__"])?)) });
            }
            if let Some(all) = defines {
                let entries = all[i].as_object().filter(|d| d.len() <= 16).ok_or("Invalid Material defines")?;
                for (name, v) in entries {
                    if !(4..=64).contains(&name.len()) || !name.starts_with("RO_")
                        || !name.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_') {
                        return Err(format!("Unsupported define {name}"));
                    }
                    let value = match v.as_bool() {
                        Some(b) => Value::Bool(b),
                        None => Value::Int(v.as_i64().filter(|n| i16::try_from(*n).is_ok())
                            .ok_or("Expected boolean or signed 16-bit define")?),
                    };
                    fields.push(Field { name: name.clone(), value });
                }
            }
            passes.push(fields);
        }
        Ok(Self { raw, technique, effect, passes })
    }

    pub fn edited(&self, pass: usize, key: &str, value: &Value) -> Result<String, String> {
        let field = self.passes.get(pass).and_then(|p| p.iter().find(|f| f.name == key))
            .ok_or("Unknown Material pass or field")?;
        let mut raw = self.raw.clone();
        match (&field.value, value) {
            (Value::Color(_), Value::Color(c)) => {
                let color = &mut raw["_props"][pass][key];
                for (channel, byte) in [("r", c.r), ("g", c.g), ("b", c.b), ("a", c.a)] {
                    color[channel] = json!(byte);
                }
            }
            (Value::Asset(_), Value::Asset(Some(id))) => {
                raw["_props"][pass][key]["__uuid__"] = json!(uuid(&json!(id))?);
            }
            (Value::Bool(_), Value::Bool(b)) => raw["_defines"][pass][key] = json!(b),
            (Value::Int(_), Value::Int(n)) if i16::try_from(*n).is_ok() => raw["_defines"][pass][key] = json!(n),
            _ => return Err("Invalid value for Material property".into()),
        }
        let text = serde_json::to_string_pretty(&raw).map_err(|e| e.to_string())? + "\n";
        if text.len() > MAX_BYTES { return Err("Edited Material exceeds 64 KiB".into()); }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = include_str!("../../sample-project/assets/prism.mtl");

    #[test]
    fn edit_one_pass_preserving_all_other_properties() {
        let mut original: Json = serde_json::from_str(SAMPLE).unwrap();
        original["_props"][0]["extra"] = json!({"keep": 1});
        original["_defines"][0]["RO_COUNT"] = json!(3);
        let doc = Material::parse(&original.to_string()).unwrap();
        let changed = doc.edited(1, "mainColor", &Value::Color(Color::rgba(1, 2, 3, 4))).unwrap();
        let result: Json = serde_json::from_str(&changed).unwrap();
        original["_props"][1]["mainColor"] = json!({"__type__":"cc.Color","r":1,"g":2,"b":3,"a":4});
        assert_eq!(result, original);
        assert!(doc.edited(0, "RO_COUNT", &Value::Int(-32768)).is_ok());
        assert!(doc.edited(0, "RO_COUNT", &Value::Int(32768)).is_err());
        assert!(doc.edited(0, "RO_FLIP", &Value::Int(1)).is_err());
        assert!(doc.edited(2, "RO_FLIP", &Value::Bool(false)).is_err());
        assert!(doc.edited(1, "detailTexture", &Value::Asset(None)).is_err());
        assert!(Material::parse(&SAMPLE.replace("RO_FLIP", "bad")).is_err());
        assert!(Material::parse(&SAMPLE.replace("255", "256")).is_err());
    }
}
