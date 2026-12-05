use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use yaml_rust2::ScanError;
use yaml_rust2::parser::{Event, Parser};
use yaml_rust2::scanner::TScalarStyle;

// SECURITY: catalog files need three levels at most; the limit stops hostile
// input from building deep values that exhaust the stack.
const MAX_DEPTH: usize = 32;

#[derive(Debug, thiserror::Error)]
pub enum YamlError {
    #[error(transparent)]
    Syntax(#[from] ScanError),
    #[error("YAML aliases are not allowed (line {line})")]
    Alias { line: usize },
    #[error("YAML is nested deeper than {MAX_DEPTH} levels (line {line})")]
    TooDeep { line: usize },
    #[error("duplicate key `{key}` (line {line})")]
    DuplicateKey { key: String, line: usize },
    #[error("mapping keys must be plain strings (line {line})")]
    NonStringKey { line: usize },
    #[error("only one YAML document is allowed (line {line})")]
    MultipleDocuments { line: usize },
    #[error("unbalanced YAML structure (line {line})")]
    Unbalanced { line: usize },
    #[error("the document must be a mapping")]
    NotAMapping,
    #[error(transparent)]
    Schema(#[from] serde_json::Error),
}

pub fn from_str<T: DeserializeOwned>(text: &str) -> Result<T, YamlError> {
    let value = Builder::default().build(text)?;
    Ok(serde_json::from_value(value)?)
}

enum Frame {
    Sequence(Vec<Value>),
    Mapping {
        map: Map<String, Value>,
        key: Option<String>,
    },
}

#[derive(Default)]
struct Builder {
    stack: Vec<Frame>,
    root: Option<Value>,
    documents: usize,
}

impl Builder {
    fn build(mut self, text: &str) -> Result<Value, YamlError> {
        let mut parser = Parser::new_from_str(text);
        loop {
            let (event, mark) = parser.next_token()?;
            let line = mark.line();
            match event {
                Event::StreamEnd => break,
                Event::DocumentStart => {
                    self.documents += 1;
                    if self.documents > 1 {
                        return Err(YamlError::MultipleDocuments { line });
                    }
                }
                Event::Alias(_) => return Err(YamlError::Alias { line }),
                Event::SequenceStart(..) => self.open(Frame::Sequence(Vec::new()), line)?,
                Event::MappingStart(..) => self.open(
                    Frame::Mapping {
                        map: Map::new(),
                        key: None,
                    },
                    line,
                )?,
                Event::SequenceEnd | Event::MappingEnd => self.close(line)?,
                Event::Scalar(text, style, ..) => self.add(string_or_null(text, style), line)?,
                Event::Nothing | Event::StreamStart | Event::DocumentEnd => {}
            }
        }
        match self.root {
            None | Some(Value::Null) => Ok(Value::Object(Map::new())),
            Some(value @ Value::Object(_)) => Ok(value),
            Some(_) => Err(YamlError::NotAMapping),
        }
    }

    fn open(&mut self, frame: Frame, line: usize) -> Result<(), YamlError> {
        if self.stack.len() >= MAX_DEPTH {
            return Err(YamlError::TooDeep { line });
        }
        self.stack.push(frame);
        Ok(())
    }

    fn close(&mut self, line: usize) -> Result<(), YamlError> {
        let value = match self.stack.pop() {
            Some(Frame::Sequence(items)) => Value::Array(items),
            Some(Frame::Mapping { map, key: None }) => Value::Object(map),
            Some(Frame::Mapping { key: Some(_), .. }) | None => {
                return Err(YamlError::Unbalanced { line });
            }
        };
        self.add(value, line)
    }

    fn add(&mut self, value: Value, line: usize) -> Result<(), YamlError> {
        match self.stack.last_mut() {
            None => self.root = Some(value),
            Some(Frame::Sequence(items)) => items.push(value),
            Some(Frame::Mapping { map, key }) => match key.take() {
                Some(k) if map.contains_key(&k) => {
                    return Err(YamlError::DuplicateKey { key: k, line });
                }
                Some(k) => {
                    map.insert(k, value);
                }
                None => match value {
                    Value::String(k) => *key = Some(k),
                    _ => return Err(YamlError::NonStringKey { line }),
                },
            },
        }
        Ok(())
    }
}

fn string_or_null(text: String, style: TScalarStyle) -> Value {
    let is_null = style == TScalarStyle::Plain
        && matches!(text.as_str(), "" | "~" | "null" | "Null" | "NULL");
    if is_null {
        Value::Null
    } else {
        Value::String(text)
    }
}
