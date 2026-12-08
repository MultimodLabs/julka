use serde_json::Value;

use crate::providers::DecodeError;

pub(super) fn input_or_empty(input: &Value) -> Value {
    match input {
        Value::Null => Value::Object(Default::default()),
        other => other.clone(),
    }
}

pub(super) fn content_blocks(message: &Value) -> impl Iterator<Item = &Value> {
    message["message"]["content"]
        .as_array()
        .into_iter()
        .flatten()
}

pub(super) fn required(
    value: &Value,
    field: &'static str,
    element: &'static str,
) -> Result<String, DecodeError> {
    value[field]
        .as_str()
        .map(str::to_owned)
        .ok_or(DecodeError::MissingField { element, field })
}
