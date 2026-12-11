use std::{backtrace::Backtrace, error::Error, fmt};

type Source = Box<dyn Error + Send + Sync>;

#[derive(Debug)]
pub struct Report {
    context: Vec<String>,
    source: Option<Source>,
    backtrace: Backtrace,
}

impl Report {
    pub fn message(message: impl Into<String>) -> Self {
        Self {
            context: vec![message.into()],
            source: None,
            backtrace: Backtrace::force_capture(),
        }
    }

    pub fn from_source(source: impl Error + Send + Sync + 'static) -> Self {
        let source: Source = Box::new(source);
        match source.downcast::<Self>() {
            Ok(report) => *report,
            Err(source) => Self {
                context: Vec::new(),
                source: Some(source),
                backtrace: Backtrace::force_capture(),
            },
        }
    }

    pub fn diagnostic(&self) -> String {
        use fmt::Write as _;

        let context = self.context.iter().rev().cloned();
        let sources = std::iter::successors(self.source(), |&source| source.source())
            .map(ToString::to_string);
        let mut messages = context.chain(sources);
        let mut output = format!("Error: {}\n", messages.next().unwrap_or_default());
        for (depth, cause) in messages.enumerate() {
            let indent = "  ".repeat(depth + 1);
            let _ = writeln!(output, "{indent}Caused by: {cause}");
        }
        let _ = write!(output, "Backtrace:\n{}", self.backtrace);
        output
    }
}

impl fmt::Display for Report {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.context.is_empty() {
            if let Some(source) = &self.source {
                return write!(out, "{source}");
            }
        }
        let mut context = self.context.iter().rev();
        if let Some(message) = context.next() {
            write!(out, "{message}")?;
            for message in context {
                write!(out, ": {message}")?;
            }
        }
        Ok(())
    }
}

impl Error for Report {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|source| source as &dyn Error)
    }
}

pub trait WithContext<T> {
    fn with_context<C: Into<String>>(self, context: impl FnOnce() -> C) -> Result<T, Report>;
}

impl<T, E: Error + Send + Sync + 'static> WithContext<T> for Result<T, E> {
    fn with_context<C: Into<String>>(self, context: impl FnOnce() -> C) -> Result<T, Report> {
        self.map_err(|source| {
            let mut report = Report::from_source(source);
            report.context.push(context().into());
            report
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{backtrace::BacktraceStatus, io};

    #[test]
    fn context_is_lazy_and_preserves_source_and_backtrace() {
        assert_eq!(
            Ok::<_, io::Error>(42)
                .with_context(|| -> String { panic!("evaluated on success") })
                .unwrap(),
            42
        );
        let report = Err::<(), _>(io::Error::new(io::ErrorKind::NotFound, "missing"))
            .with_context(|| "read the file")
            .unwrap_err();
        assert_eq!(report.backtrace.status(), BacktraceStatus::Captured);
        let backtrace = report.backtrace.to_string();
        let report = Err::<(), _>(report)
            .with_context(|| "load Drawing")
            .unwrap_err();
        assert_eq!(report.to_string(), "load Drawing: read the file");
        assert_eq!(report.backtrace.to_string(), backtrace);
        let cause = report
            .source()
            .unwrap()
            .downcast_ref::<io::Error>()
            .unwrap();
        assert_eq!(cause.kind(), io::ErrorKind::NotFound);
        assert!(report.diagnostic().starts_with(
            "Error: load Drawing\n  Caused by: read the file\n    Caused by: missing\nBacktrace:\n"
        ));
    }
}
