//! One JSON message per line, over any stream.

use std::fmt;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;

const END_OF_LINE: u8 = b'\n';

/// Why a message did not get through. It never quotes the line: settings carry a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    Io(ErrorKind),
    /// The stream ended inside a line.
    Cut,
    /// The line is no message of this kind; where it stopped making sense.
    Broken {
        column: usize,
    },
    /// The message cannot be written as JSON.
    Unwritable,
}

impl fmt::Display for FrameError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::Io(kind) => write!(out, "stream: {kind}"),
            FrameError::Cut => write!(out, "the stream ended inside a message"),
            FrameError::Broken { column } => write!(out, "no message, at column {column}"),
            FrameError::Unwritable => write!(out, "a message that cannot be written"),
        }
    }
}

impl std::error::Error for FrameError {}

/// Writes `message` as one line, in one call.
pub fn send(to: &mut impl Write, message: &impl Serialize) -> Result<(), FrameError> {
    let mut line = serde_json::to_vec(message).map_err(|_| FrameError::Unwritable)?;
    line.push(END_OF_LINE);
    to.write_all(&line)
        .and_then(|()| to.flush())
        .map_err(|why| FrameError::Io(why.kind()))
}

/// The messages of a stream, line by line.
pub struct Lines<R> {
    from: BufReader<R>,
    line: Vec<u8>,
}

impl<R: Read> Lines<R> {
    pub fn new(from: R) -> Lines<R> {
        Lines {
            from: BufReader::new(from),
            line: Vec::new(),
        }
    }

    /// The next message; None at the end of the stream. Waits as the stream does.
    pub fn read<T: DeserializeOwned>(&mut self) -> Result<Option<T>, FrameError> {
        self.line.clear();
        let read = self.from.read_until(END_OF_LINE, &mut self.line);
        if read.map_err(|why| FrameError::Io(why.kind()))? == 0 {
            return Ok(None);
        }
        if self.line.last() != Some(&END_OF_LINE) {
            return Err(FrameError::Cut);
        }
        serde_json::from_slice(&self.line)
            .map(Some)
            .map_err(|why| FrameError::Broken {
                column: why.column(),
            })
    }
}
