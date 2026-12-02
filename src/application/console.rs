//! Editor log shown by the Console panel.

use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LogLevel {
    Log,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            LogLevel::Log => "log",
            LogLevel::Info => "info",
            LogLevel::Warn => "warn",
            LogLevel::Error => "error",
        }
    }

    pub fn parse(s: &str) -> LogLevel {
        match s {
            "info" => LogLevel::Info,
            "warn" | "warning" => LogLevel::Warn,
            "error" => LogLevel::Error,
            _ => LogLevel::Log,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub level: LogLevel,
    pub text: String,
    pub source: String,
    pub time: SystemTime,
    /// Identical consecutive messages collapse into one line with a counter.
    pub count: u32,
}

#[derive(Default)]
pub struct Console {
    entries: Vec<LogEntry>,
    limit: usize,
}

impl Console {
    pub fn new(limit: usize) -> Self {
        Self { entries: Vec::new(), limit: limit.max(10) }
    }

    pub fn push(&mut self, level: LogLevel, source: &str, text: impl Into<String>) {
        let text = text.into();
        if let Some(last) = self.entries.last_mut()
            && last.level == level
            && last.text == text
            && last.source == source
        {
            last.count += 1;
            last.time = SystemTime::now();
            return;
        }
        self.entries.push(LogEntry { level, text, source: source.to_owned(), time: SystemTime::now(), count: 1 });
        if self.entries.len() > self.limit {
            let extra = self.entries.len() - self.limit;
            self.entries.drain(..extra);
        }
    }

    pub fn log(&mut self, text: impl Into<String>) {
        self.push(LogLevel::Log, "editor", text);
    }
    pub fn info(&mut self, text: impl Into<String>) {
        self.push(LogLevel::Info, "editor", text);
    }
    pub fn warn(&mut self, text: impl Into<String>) {
        self.push(LogLevel::Warn, "editor", text);
    }
    pub fn error(&mut self, text: impl Into<String>) {
        self.push(LogLevel::Error, "editor", text);
    }

    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn count(&self, level: LogLevel) -> usize {
        self.entries.iter().filter(|e| e.level == level).map(|e| e.count as usize).sum()
    }
}
