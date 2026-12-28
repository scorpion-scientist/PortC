//! Neutral storage operations. Only the adapter modules know source and target syntax.
pub(crate) mod extract;
mod summary;
pub mod timeline;
pub(crate) use summary::{concurrent, publish};
pub(crate) mod observe;
pub(crate) mod synthesis;

use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Sort {
    Word32,
    Identity,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Shape {
    pub label: String,
    pub fields: Vec<(String, Sort)>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Path {
    pub root: usize,
    pub links: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Value {
    Path(Path),
    Input(usize),
    Constant(u32),
    Load(Path, String, usize),
    Equal(Path, Path),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Operation {
    Store(Path, String, usize, Value),
    Return(Value),
    Forward(String, Vec<Value>),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Region {
    pub shape: Shape,
    pub arguments: Vec<(String, Sort)>,
    pub operations: Vec<Operation>,
    pub returns_word: bool,
}
impl Region {
    pub fn linked(&self) -> bool {
        !self.shape.fields.is_empty()
    }
    pub fn writes(&self) -> bool {
        self.operations
            .iter()
            .any(|x| matches!(x, Operation::Store(..) | Operation::Forward(..)))
    }
    pub fn compatible(&self, target: &str, other: &Self) -> bool {
        self.shape == other.shape
            && self.operations.iter().any(|op| {
                let Operation::Forward(name, args) = op else {
                    return false;
                };
                name == target
                    && self.returns_word == other.returns_word
                    && args.len() == other.arguments.len()
                    && args.iter().zip(&other.arguments).all(|(arg, (_, sort))| {
                        matches!(
                            (arg, sort),
                            (Value::Path(_), Sort::Identity)
                                | (Value::Input(_) | Value::Constant(_), Sort::Word32)
                        )
                    })
            })
    }
}
