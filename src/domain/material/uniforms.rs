//! Reflect numeric uniforms from the JSON Camera V2 Effect subset.
use super::{Field, Json, Material, Value, json};

fn number(value: &Json) -> Result<f64, String> {
    value.as_f64().filter(|n| (*n as f32).is_finite()).ok_or("Expected finite float32".into())
}

fn numeric_name(key: &str) -> bool {
    let bytes = key.as_bytes();
    (2..=48).contains(&bytes.len()) && bytes[0] == b'u' && bytes[1].is_ascii_uppercase()
        && bytes.iter().all(u8::is_ascii_alphanumeric) && !key.ends_with("Texture")
}

fn reflect(name: &str, spec: &Json, raw: &Json) -> Result<Field, String> {
    let width = match spec["type"].as_str() {
        Some("float") => 1,
        Some("vec2") => 2,
        Some("vec3") => 3,
        Some("vec4") => 4,
        _ => return Err(format!("Unsupported uniform type for {name}")),
    };
    if spec.as_object().unwrap().keys().any(|k| k != "type" && k != "range") {
        return Err(format!("Unknown metadata for {name}"));
    }
    let mut range = None;
    if let Some(bounds) = spec.get("range") {
        if width != 1 || !bounds.as_array().is_some_and(|v| v.len() == 2) {
            return Err(format!("Expected float range for {name}"));
        }
        let (min, max) = (number(&bounds[0])?, number(&bounds[1])?);
        if min >= max { return Err(format!("Invalid range for {name}")); }
        range = Some((min, max));
    }
    let value = if width == 1 {
        Value::Float(number(raw)?)
    } else {
        let items = raw.as_array().filter(|v| v.len() == width).ok_or("Wrong vector width")?;
        Value::Array(items.iter().map(|n| number(n).map(Value::Float)).collect::<Result<_, _>>()?)
    };
    let field = Field { name: name.into(), value, range };
    field.numeric_json(&field.value)?;
    Ok(field)
}

impl Field {
    pub(super) fn numeric_json(&self, input: &Value) -> Result<Json, String> {
        match (&self.value, input) {
            (Value::Float(_), Value::Float(n)) if (*n as f32).is_finite()
                && self.range.is_none_or(|(min, max)| (min..=max).contains(n)) => Ok(json!(n)),
            (Value::Array(old), Value::Array(values)) if old.len() == values.len() => {
                values.iter().map(|v| match v {
                    Value::Float(n) if (*n as f32).is_finite() => Ok(json!(n)),
                    _ => Err("Invalid vector component".to_string()),
                }).collect::<Result<Vec<_>, _>>().map(Json::Array)
            }
            _ => Err(format!("Invalid value or range for {}", self.name)),
        }
    }
}

impl Material {
    pub fn needs_uniforms(&self) -> bool {
        self.raw["_props"].as_array().unwrap().iter().any(|p|
            p.as_object().unwrap().keys().any(|k| numeric_name(k)))
    }

    pub fn with_effect(mut self, effect: &str) -> Result<Self, String> {
        if effect.len() > 128 * 1024 { return Err("Effect exceeds 128 KiB".into()); }
        let (body, _) = effect.trim_start().strip_prefix("CCEffect").and_then(|s|
            s.trim_start().strip_prefix("%{")).and_then(|s| s.split_once("}%"))
            .ok_or("Missing CCEffect metadata")?;
        let meta: Json = serde_json::from_str(body).map_err(|e| e.to_string())?;
        let passes = meta["techniques"][self.technique as usize]["passes"].as_array()
            .filter(|p| p.len() == self.passes.len()).ok_or("Effect pass count mismatch")?;
        for (index, pass) in passes.iter().enumerate() {
            let raw = self.raw["_props"][index].as_object().unwrap();
            let declarations = pass.get("properties").map(|v| v.as_object()
                .ok_or("Invalid Effect properties")).transpose()?;
            let mut names: Vec<_> = raw.keys().filter(|k| numeric_name(k)).collect();
            names.sort();
            if names.len() > 16 { return Err("At most 16 numeric uniforms per pass".into()); }
            for key in declarations.into_iter().flat_map(|d| d.keys()).filter(|k| numeric_name(k)) {
                if !raw.contains_key(key) { return Err(format!("Missing {key} in pass {index}")); }
            }
            for key in names {
                let spec = declarations.and_then(|d| d.get(key)).ok_or_else(|| format!("Undeclared {key}"))?;
                self.passes[index].push(reflect(key, spec, &raw[key]).map_err(|e| format!("Pass {index} {key}: {e}"))?);
            }
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uniform_edits_obey_effect_ranges_width_and_pass_ownership() {
        let doc = Material::parse(include_str!("../../../sample-project/assets/prism.mtl")).unwrap();
        let effect = include_str!("../../../sample-project/assets/prism.effect");
        assert!(doc.needs_uniforms());
        assert!(doc.clone().with_effect(&effect.replace("uGain", "uOther")).is_err());
        let doc = doc.with_effect(effect).unwrap();
        for n in [-0.1, 2.01, f64::NAN, f64::MAX] {
            assert!(doc.edited(1, "uGain", &Value::Float(n)).is_err());
        }
        let items = Value::Array(vec![Value::Float(0.5); 3]);
        assert!(doc.edited(0, "uOffset", &items).is_err());
        let text = doc.edited(1, "uTint", &items).unwrap();
        let mut expected = doc.raw.clone();
        expected["_props"][1]["uTint"] = json!([0.5,0.5,0.5]);
        assert_eq!(serde_json::from_str::<Json>(&text).unwrap(), expected);
    }
}
