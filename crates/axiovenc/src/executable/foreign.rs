//! C ABI v1. The selected contract owns visibility and the positional signature.
use crate::{
    Program, Result, Sources, Span, error,
    ir::{Signature, Ty},
};
use std::{collections::BTreeSet, fmt::Write};

/// Matching backend input and C11 declaration for one explicitly selected operation.
pub struct CExport {
    pub source: String,
    pub header: String,
}

fn invalid(span: Span, message: &str) -> Box<crate::Diagnostic> {
    error("E6003", "export", span, message)
}

impl Program {
    /// Select a public pure contract without requiring an application entry point.
    pub fn c_export(&self, name: &str, sources: &Sources) -> Result<CExport> {
        let f = self
            .0
            .functions
            .get(name)
            .ok_or_else(|| invalid(Span::NONE, "Unknown export"))?;
        let sig = &f.sig;
        if !self.0.public_specs.contains(name)
            || f.spec.is_none()
            || f.constructor
            || name.starts_with('@')
        {
            return Err(invalid(
                sig.span,
                "Export requires an accessible specification",
            ));
        }
        if sig.console
            || !sig.generics.is_empty()
            || !f.branches.rejects.is_empty()
            || !sig
                .params
                .iter()
                .all(|(_, ty)| matches!(ty, Ty::Int | Ty::Bool))
            || !matches!(sig.output, Ty::Int | Ty::Bool | Ty::Unit)
        {
            return Err(invalid(
                f.spec.unwrap_or(sig.span),
                "Export requires a pure monomorphic operation with Int or Bool arguments and an Int, Bool or Unit result",
            ));
        }
        let executable = self.lower_entry(name, false)?;
        let mut source = String::new();
        executable.routines(&mut source);
        let mut files = BTreeSet::new();
        source.push_str("static SITES: &[(u32,u32,u32)] = &[\n");
        for &span in &executable.sites {
            let (_, line, column) = sources
                .coordinates(span)
                .ok_or_else(|| invalid(span, "Missing export source location"))?;
            let file = span.file.number();
            if [file, line, column]
                .into_iter()
                .any(|n| u32::try_from(n).is_err())
            {
                return Err(invalid(span, "Source location exceeds C ABI v1 limits"));
            }
            files.insert(file);
            writeln!(source, "({file},{line},{column}),").unwrap();
        }
        source.push_str("];\n");
        source.push_str(BOUNDARY);
        let params = (0..sig.params.len())
            .map(|i| format!("p{i}"))
            .collect::<Vec<_>>();
        let decl = params
            .iter()
            .map(|p| format!("{p}:i64"))
            .collect::<Vec<_>>()
            .join(",");
        let entry = executable.functions[0].site;
        writeln!(
            source,
            "pub extern \"C\" fn axioven_v1_call({decl}) -> AxiovenResult {{"
        )
        .unwrap();
        for (i, (_, ty)) in sig.params.iter().enumerate() {
            if *ty == Ty::Bool {
                writeln!(
                    source,
                    "if !matches!(p{i}, 0 | 1) {{ return failure(6004, {entry}, None); }}"
                )
                .unwrap();
            }
        }
        writeln!(
            source,
            "match f0(0, {entry}, &[{}], &mut std::io::sink()) {{",
            params.join(",")
        )
        .unwrap();
        source.push_str(RETURN);
        Ok(CExport {
            source,
            header: header(name, sig, sources, &files),
        })
    }
}

// Encode paths entirely as bytes. Newlines, comment markers and trigraphs
// in a project filename must never reach the host preprocessor as tokens.
fn header(name: &str, sig: &Signature, sources: &Sources, files: &BTreeSet<usize>) -> String {
    let mut h = String::from(HEADER);
    for (id, path, _) in sources
        .files()
        .filter(|(id, _, _)| files.contains(&id.number()))
    {
        write!(h, "    case {}: return \"", id.number()).unwrap();
        for byte in path.bytes() {
            write!(h, "\\{byte:03o}").unwrap();
        }
        h.push_str("\";\n");
    }
    h.push_str("    default: return \"\";\n    }\n}\n");
    // All names here are checked Axioven identifiers, never arbitrary CLI text.
    writeln!(h, "/* {name} returns {:?} */", sig.output).unwrap();
    let mut params = sig
        .params
        .iter()
        .enumerate()
        .map(|(i, (n, ty))| format!("int64_t p{i} /* {n} {ty:?} */"))
        .collect::<Vec<_>>()
        .join(", ");
    if params.is_empty() {
        params.push_str("void");
    }
    writeln!(h, "AxiovenResult axioven_v1_call({params});\n#endif").unwrap();
    h
}

const HEADER: &str = r#"#ifndef AXIOVEN_V1_H
#define AXIOVEN_V1_H
#include <stdint.h>
typedef struct {
    int64_t value;
    uint32_t status, file, line, column;
    uint32_t related_file, related_line, related_column, reserved;
} AxiovenResult;
enum {
    AXIOVEN_OK = 0, AXIOVEN_OVERFLOW = 4001, AXIOVEN_DIVISION_BY_ZERO = 4002,
    AXIOVEN_DEPTH = 4003, AXIOVEN_RESOURCE = 4004, AXIOVEN_INEXACT = 4006,
    AXIOVEN_INTERNAL = 4099, AXIOVEN_PRECONDITION = 4101, AXIOVEN_POSTCONDITION = 4102,
    AXIOVEN_CONSTRAINT = 4105, AXIOVEN_INVALID_BOOL = 6004
};
static inline const char *axioven_v1_source(uint32_t file) {
    switch (file) {
"#;

const BOUNDARY: &str = r#"
#[repr(C)]
#[derive(Default)]
pub struct AxiovenResult {
    value: i64,
    status: u32, file: u32, line: u32, column: u32,
    related_file: u32, related_line: u32, related_column: u32, reserved: u32,
}
fn failure(status: u32, site: usize, related: Option<usize>) -> AxiovenResult {
    let (file,line,column) = SITES[site];
    let (related_file,related_line,related_column) = related.map(|i| SITES[i]).unwrap_or_default();
    AxiovenResult { status, file, line, column, related_file, related_line, related_column, ..Default::default() }
}
// SAFETY: ADR-0023 reserves this one fixed symbol in the host namespace.
// The matching header specifies the exact native by-value C signature.
#[unsafe(no_mangle)]
"#;
const RETURN: &str = r#"
    Ok(value) => AxiovenResult { value, ..Default::default() },
    Err(f) => failure(f.code.strip_prefix('R').and_then(|n| n.parse().ok()).unwrap_or(4099), f.site, f.related),
    }
}
"#;
