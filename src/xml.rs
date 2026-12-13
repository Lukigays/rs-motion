//! Minimal XML tree: enough to read Alight-Motion-style project files
//! (scene -> elements -> keyframe/animator hierarchies).

#[derive(Debug, Clone, Default)]
pub struct XmlNode {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<XmlNode>,
}

impl XmlNode {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn f32_attr(&self, key: &str) -> Option<f32> {
        self.attr(key).and_then(|v| v.trim().parse().ok())
    }

    pub fn i64_attr(&self, key: &str) -> Option<i64> {
        self.attr(key).and_then(|v| v.trim().parse().ok())
    }

    #[allow(dead_code)] // convenience accessor used by tests
    pub fn child(&self, name: &str) -> Option<&XmlNode> {
        self.children.iter().find(|c| c.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a XmlNode> {
        self.children.iter().filter(move |c| c.name == name)
    }
}

/// Parse an XML document into a tree. Unknown syntax is tolerated leniently:
/// attributes may be single- or double-quoted, comments and processing
/// instructions are skipped, text nodes are ignored.
pub fn parse(input: &str) -> Result<XmlNode, String> {
    let mut root = XmlNode {
        name: String::new(),
        attrs: Vec::new(),
        children: Vec::new(),
    };
    let mut stack: Vec<XmlNode> = Vec::new();
    let bytes: Vec<char> = input.chars().collect();
    let mut i = 0usize;

    while i < bytes.len() {
        // find next tag
        if bytes[i] != '<' {
            i += 1;
            continue;
        }
        // comments / declarations
        if bytes.len() > i + 3 && bytes[i..i + 4].iter().collect::<String>() == "<!--" {
            let end = find(&bytes, i, "-->").ok_or("unterminated comment")?;
            i = end + 3;
            continue;
        }
        if bytes.len() > i + 1 && bytes[i + 1] == '?' {
            let end = find(&bytes, i, "?>").ok_or("unterminated processing instruction")?;
            i = end + 2;
            continue;
        }
        let close = find_char(&bytes, i, '>').ok_or("unterminated tag")?;
        let inner: String = bytes[i + 1..close].iter().collect();
        let inner = inner.trim();

        if let Some(rest) = inner.strip_prefix('/') {
            // closing tag
            let name = rest.trim();
            match stack.pop() {
                Some(node) if node.name == name => {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(node);
                    } else if root.name.is_empty() {
                        root = node;
                    } else {
                        return Err(format!("multiple root elements, second is <{name}>"));
                    }
                }
                Some(node) => {
                    return Err(format!(
                        "mismatched closing tag </{name}> for <{}>",
                        node.name
                    ))
                }
                None => return Err(format!("closing tag </{name}> without opening tag")),
            }
        } else if inner.ends_with('/') {
            // self closing
            let node = parse_open_tag(inner.trim_end_matches('/').trim())?;
            if let Some(parent) = stack.last_mut() {
                parent.children.push(node);
            } else if root.name.is_empty() {
                root = node;
            } else {
                return Err(format!("multiple root elements, second is <{}>", node.name));
            }
        } else {
            // opening tag
            let node = parse_open_tag(inner)?;
            stack.push(node);
        }
        i = close + 1;
    }
    if !stack.is_empty() {
        return Err(format!("unclosed tag <{}>", stack.last().unwrap().name));
    }
    if root.name.is_empty() {
        return Err("no root element".into());
    }
    Ok(root)
}

fn parse_open_tag(src: &str) -> Result<XmlNode, String> {
    let mut it = src.char_indices().peekable();
    let mut name = String::new();
    // name: up to whitespace
    while let Some(&(_, c)) = it.peek() {
        if c.is_whitespace() {
            break;
        }
        name.push(c);
        it.next();
    }
    if name.is_empty() {
        return Err("empty tag name".into());
    }
    let mut attrs = Vec::new();
    loop {
        // skip whitespace
        while let Some(&(_, c)) = it.peek() {
            if c.is_whitespace() {
                it.next();
            } else {
                break;
            }
        }
        let Some(&(start, _)) = it.peek() else { break };
        // key up to '='
        let mut key = String::new();
        let mut eq_pos = None;
        while let Some(&(pos, c)) = it.peek() {
            if c == '=' {
                eq_pos = Some(pos);
                it.next();
                break;
            }
            if c.is_whitespace() {
                it.next();
                break;
            }
            key.push(c);
            it.next();
        }
        let Some(_) = eq_pos else {
            // attribute without value; store as empty
            if !key.is_empty() {
                attrs.push((key, String::new()));
            }
            continue;
        };
        // value: quoted or bare
        match it.peek() {
            Some(&(_, q)) if q == '"' || q == '\'' => {
                it.next();
                let mut val = String::new();
                let mut closed = false;
                while let Some(&(_, c)) = it.peek() {
                    it.next();
                    if c == q {
                        closed = true;
                        break;
                    }
                    val.push(c);
                }
                if !closed {
                    return Err(format!("unterminated attribute value for {key}"));
                }
                attrs.push((key, val));
            }
            Some(&(_, _)) => {
                let mut val = String::new();
                while let Some(&(_, c)) = it.peek() {
                    if c.is_whitespace() {
                        break;
                    }
                    val.push(c);
                    it.next();
                }
                attrs.push((key, val));
            }
            None => return Err(format!("missing value for attribute {key}")),
        }
        let _ = start;
    }
    Ok(XmlNode {
        name,
        attrs,
        children: Vec::new(),
    })
}

fn find(buf: &[char], from: usize, pat: &str) -> Option<usize> {
    let p: Vec<char> = pat.chars().collect();
    (from..buf.len().saturating_sub(p.len() - 1)).find(|&i| buf[i..i + p.len()] == p[..])
}

fn find_char(buf: &[char], from: usize, c: char) -> Option<usize> {
    (from..buf.len()).find(|&i| buf[i] == c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_project() {
        let x = r##"<?xml version="1.0"?>
        <scene width="1080" height="1920" duration="5000">
          <element type="shape" x="10">
            <element type="text" value="hi"/>
          </element>
        </scene>"##;
        let root = parse(x).unwrap();
        assert_eq!(root.name, "scene");
        assert_eq!(root.f32_attr("width"), Some(1080.0));
        let elem = root.child("element").unwrap();
        assert_eq!(elem.child("element").unwrap().attr("value"), Some("hi"));
    }

    #[test]
    fn rejects_mismatched_tags() {
        assert!(parse("<a><b></a></b>").is_err());
    }
}
