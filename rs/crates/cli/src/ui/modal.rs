//! Interactions that take over the keyboard until they finish: questions
//! and inputs in the prompt line, the new-property row and the value editor.

use zeroize::Zeroizing;

use crate::input::LineInput;
use crate::textarea::TextArea;

pub enum Modal {
    /// A yes/no question in the prompt line.
    Confirm {
        question: String,
        default: bool,
        action: Pending,
    },
    /// Locked: the prompt takes the password.
    Unlock { input: LineInput },
    /// A new entry typed line by line in the prompt.
    NewFile {
        path: Vec<String>,
        content: Zeroizing<String>,
        line: LineInput,
    },
    /// The name of a new property, typed in the entry's last row.
    NewProperty { file: Vec<String>, input: LineInput },
    /// A property value in the editor over the panels.
    EditValue {
        file: Vec<String>,
        line: usize,
        name: String,
        area: TextArea,
    },
    /// A property being renamed in the prompt line.
    RenameProperty {
        file: Vec<String>,
        line: usize,
        old: String,
        input: LineInput,
    },
}

/// What a confirmed question does.
pub enum Pending {
    Delete(Vec<String>),
    Save(Vec<String>, Zeroizing<String>),
}
