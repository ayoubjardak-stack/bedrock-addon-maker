//! Opening a model in Blockbench's web app, inside Fire Maker.
//!
//! Blockbench reads `?loadtype=json&loadname=…&loaddata=…` when it starts. Its parser
//! (`js/web.ts`) runs `decodeURIComponent` on the whole query first, and only then splits it on
//! `&` and on the first `=` of each part. So:
//! - a space must be `%20`, because `+` is never turned back into a space;
//! - an `&` inside the model would cut the model in two, so it is written as `\u0026`, which
//!   means the same thing in JSON.
//!
//! Very large models would make the address too long, so those are handed to the page with a
//! script once it has loaded.

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};

/// Everything but letters, digits and `-_.~` is percent-encoded.
const ENCODE: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'~');

/// The longest address handed to the webview. WebView2 takes up to 2 MB.
pub const MAX_ADDRESS: usize = 1_500_000;

pub const HOME: &str = "https://web.blockbench.net/";

/// The model as one line of JSON that Blockbench can read back.
pub fn compact_model(text: &str) -> Result<String, String> {
    let value = crate::project::parse_json_lenient(text).map_err(|e| format!("The model file isn't valid JSON: {e}"))?;
    let compact = serde_json::to_string(&value).map_err(|e| e.to_string())?;
    // '&' can only appear inside JSON strings, where \u0026 means the same character.
    Ok(compact.replace('&', "\\u0026"))
}

fn clean_name(name: &str) -> String {
    let n: String = name.chars().filter(|c| !matches!(c, '&' | '=' | '?' | '#')).collect();
    if n.trim().is_empty() {
        "model.geo.json".into()
    } else {
        n
    }
}

/// The address that opens the model in Blockbench, or None when it would be too long.
pub fn address(name: &str, compact: &str) -> Option<String> {
    let data = utf8_percent_encode(compact, ENCODE).to_string();
    let name = utf8_percent_encode(&clean_name(name), ENCODE).to_string();
    let url = format!("{HOME}?loadtype=json&loadname={name}&loaddata={data}");
    (url.len() <= MAX_ADDRESS).then_some(url)
}

/// A script that opens the model once Blockbench has finished starting.
pub fn load_script(name: &str, compact: &str) -> String {
    let content = serde_json::to_string(compact).unwrap_or_else(|_| "\"\"".into());
    let name = serde_json::to_string(&clean_name(name)).unwrap_or_else(|_| "\"model.geo.json\"".into());
    format!(
        "(function(){{var f={{content:{content},name:{name},path:{name}}};var tries=0;\
         (function go(){{if(typeof loadModelFile==='function'&&window.Blockbench&&Blockbench.setup_successful){{loadModelFile(f);}}\
         else if(tries++<300){{setTimeout(go,100);}}}})();}})();"
    )
}

/// Base64 for a data address. Kept here so no extra library is needed.
pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// A script for the Blockbench page that waits until the model is open, then adds its
/// texture (a png), so the model shows painted instead of in plain colours. Blockbench's web
/// version can't find a model's texture on its own, because it can't look in the add-on's folder.
pub fn texture_script(name: &str, png: &[u8]) -> String {
    let name = serde_json::to_string(&clean_name(name)).unwrap_or_else(|_| "\"texture.png\"".into());
    let url = format!("\"data:image/png;base64,{}\"", base64(png));
    format!(
        "(function(){{var tries=0;\
         (function go(){{var ready=window.Blockbench&&Blockbench.setup_successful&&window.Project&&window.Texture&&window.Cube&&Cube.all&&Cube.all.length>0;\
         if(!ready){{if(tries++<600){{setTimeout(go,100);}}return;}}\
         if(Texture.all&&Texture.all.length>0){{return;}}\
         var t=new Texture({{name:{name}}}).fromDataURL({url}).add(false);\
         if(t&&t.setAsDefaultTexture){{t.setAsDefaultTexture();}}\
         if(t&&t.uuid){{Cube.all.forEach(function(c){{for(var k in (c.faces||{{}})){{if(!c.faces[k].texture){{c.faces[k].texture=t.uuid;}}}}}});}}\
         setTimeout(function(){{if(window.Canvas&&Canvas.updateAllFaces){{Canvas.updateAllFaces();}}}},400);}})();}})();"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Blockbench's own parser does with the address (js/web.ts).
    fn blockbench_reads(url: &str) -> std::collections::HashMap<String, String> {
        let query = url.split_once('?').map(|(_, q)| q).unwrap_or("");
        let decoded = percent_encoding::percent_decode_str(query).decode_utf8().unwrap().to_string();
        decoded
            .split('&')
            .map(|part| match part.split_once('=') {
                Some((k, v)) => (k.to_string(), v.trim_start().to_string()),
                None => (part.to_string(), String::new()),
            })
            .collect()
    }

    #[test]
    fn blockbench_gets_the_whole_model_back() {
        let pretty = "{\n  \"format_version\": \"1.12.0\",\n  \"minecraft:geometry\": [{\"description\": {\"identifier\": \"geometry.salt & pepper\"},\n  \"bones\": [{\"name\": \"a+b = c%\", \"cubes\": []}]}]\n}";
        let compact = compact_model(pretty).unwrap();
        let url = address("my car.geo.json", &compact).unwrap();
        assert!(!url.contains('+') && !url.contains(' '));
        let q = blockbench_reads(&url);
        assert_eq!(q["loadtype"], "json");
        assert_eq!(q["loadname"], "my car.geo.json");
        let back: serde_json::Value = serde_json::from_str(&q["loaddata"]).unwrap();
        let want = crate::project::parse_json_lenient(pretty).unwrap();
        assert_eq!(back, want);
        assert_eq!(back["minecraft:geometry"][0]["bones"][0]["name"], "a+b = c%");
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        let png = crate::art::Pixels::new(4, 4).png();
        assert_eq!(crate::mcp::b64(&base64(&png)).unwrap(), png);
    }

    #[test]
    fn huge_models_use_the_script() {
        let big = format!("{{\"a\":\"{}\"}}", "x".repeat(MAX_ADDRESS));
        assert!(address("big.json", &big).is_none());
        let s = load_script("big.json", &big);
        assert!(s.contains("loadModelFile(f)"));
    }
}

#[cfg(test)]
mod dump {
    /// Writes the address of a real template model to a file, to check it in a browser engine.
    #[test]
    #[ignore]
    fn dump_address() {
        let geo = crate::model_templates::geometry_json("demo", "car", "car").unwrap();
        let pretty = serde_json::to_string_pretty(&geo).unwrap();
        std::fs::write("/tmp/bb_pretty.json", &pretty).unwrap();
        let url = super::address("car.geo.json", &super::compact_model(&pretty).unwrap()).unwrap();
        std::fs::write("/tmp/bb_url.txt", url).unwrap();
        let png = crate::model_templates::texture_for("car").png();
        std::fs::write("/tmp/bb_texture.png", &png).unwrap();
        std::fs::write("/tmp/bb_texture_script.js", super::texture_script("car.png", &png)).unwrap();
        std::fs::write("/tmp/bb_load_script.js", super::load_script("car.geo.json", &super::compact_model(&pretty).unwrap())).unwrap();
    }
}
