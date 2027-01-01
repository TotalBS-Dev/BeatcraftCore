pub mod ifs;

use std::borrow::Borrow;
use std::collections::HashMap;
use std::fmt::{Debug, Display};
use std::fs;
use std::hash::{BuildHasher, Hash};
use std::iter::Peekable;
use std::num::NonZeroUsize;
use std::ops::{Bound, Range, RangeBounds};
use std::path::PathBuf;
use regex::{Match, Matches, Regex, RegexBuilder};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MinecraftVersion {
    /// 1.21.1-1.21.5
    Legacy,
    /// 1.21.6-26.2
    Ubo,
    /// 26.3+
    Modern,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Minecraft(MinecraftVersion),
    Wgpu,
}
impl Target {
    fn get_name(&self) -> &'static str {
        match self {
            Self::Wgpu => "APP_Wgpu",
            Self::Minecraft(m) => match m {
                MinecraftVersion::Legacy => "MC_Legacy",
                MinecraftVersion::Ubo => "MC_Ubo",
                MinecraftVersion::Modern => "MC_Modern"
            }
        }
    }

    fn vertex_id_name(&self) -> &'static str {
        match self {
            Self::Wgpu => "gl_VertexIndex",
            Self::Minecraft(_) => "gl_VertexID"
        }
    }

    fn layout_by_name(&self) -> bool {
        matches!(self, Self::Minecraft(MinecraftVersion::Legacy | MinecraftVersion::Ubo))
    }
}

pub struct PreProcessor {
    token_regex: Regex,
}

#[derive(Debug, thiserror::Error)]
pub enum ProcessError {
    #[error("{0}")]
    String(String)
}

const TAB: &str = "    ";

fn underline(text: &str, start: usize, end: usize) -> String {
    let selected = &text[start..end];

    let first = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let search_from = if selected.ends_with('\n') { end - 1 } else { end };
    let last = text[search_from..]
        .find('\n')
        .map_or(text.len(), |i| search_from + i);

    let block = &text[first..last];
    let single_line = !block.contains('\n');
    let width = |s: &str| s.replace('\t', TAB).chars().count();

    let mut output = Vec::new();
    let mut offset = first;
    for raw in block.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let in_line = |i: usize| i.clamp(offset, offset + line.len()) - offset;
        let (from, to) = (in_line(start), in_line(end));

        let mut carets = width(&line[from..to]);
        if single_line {
            carets = carets.max(1);
        }

        output.push(line.replace('\t', TAB));
        output.push(" ".repeat(width(&line[..from])) + &"^".repeat(carets));
        offset += raw.len() + 1;
    }
    output.join("\n")
}

/// blocks adding content within an if-endif block that has evaluated to false
struct Output {
    out: String,
    skip_depth: Option<usize>,
    stack: Vec<(bool, bool)>,
}

impl Output {
    fn push(&mut self, s: &str) {
        if self.skip_depth.is_none() {
            self.out.push_str(s)
        } else {
            for c in s.chars() {
                if c == '\n' {
                    self.out.push(c);
                }
            }
        }
    }

    fn is_writing(&self) -> bool {
        self.skip_depth.is_none()
    }

    fn enter(&mut self, depth: NonZeroUsize, b: bool) {
        let depth = depth.get();
        self.stack.push((b, false));

        if self.skip_depth.is_none() {
            if b {

            } else {
                self.skip_depth = Some(depth);
            }
        }
    }

    fn is_pending(&self, depth: usize) -> bool {
        self.skip_depth == Some(depth) && !self.stack[depth - 1].0
    }

    fn branch(&mut self, depth: usize, is_else: bool, condition: bool) -> Result<(), &'static str> {
        let Some((taken, seen_else)) = depth.checked_sub(1).and_then(|i| self.stack.get_mut(i)) else {
            return Err("Missing #if");
        };
        if *seen_else {
            return Err("Branch after #else");
        }
        *seen_else = is_else;
        if self.skip_depth.is_some_and(|d| d < depth) {
            return Ok(()); // the parent block is disabled
        }
        let take = !*taken && condition;
        *taken |= take;
        self.skip_depth = (!take).then_some(depth);
        Ok(())
    }

    fn exit(&mut self, depth: usize) {
        self.stack.pop();
        if let Some(d) = self.skip_depth
            && depth < d
        {
            self.skip_depth = None;
        }
    }

}

struct WhitespaceSkipIter<'i, 'r, 'h> {
    it: &'i mut Peekable<Matches<'r, 'h>>,
    _source: &'h str,
}

impl<'i, 'r, 'h> WhitespaceSkipIter<'i, 'r, 'h> {
    fn new(it: &'i mut Peekable<Matches<'r, 'h>>, source: &'h str) -> Self {
        Self { it, _source: source }
    }

    // /// peeks at the next non-whitespace token.
    // /// if whitespace is encountered, the iterator advances and
    // /// writes the whitespace to `whitespace_buffer`
    // ///
    // /// this writes to `whitespace_buffer` instead of output since this is only peeking,
    // /// and you might still want to insert into output before where the whitespace appears.
    // fn peek<'s>(&'s mut self, whitespace_buffer: &mut String) -> Option<&'s Match<'h>> {
    //     loop {
    //         let is_next_whitespace = {
    //             self.it.peek()?.as_str().trim().is_empty()
    //         };
    //         if !is_next_whitespace {
    //             return self.it.peek();
    //         } else {
    //             let n = self.it.next()?;
    //             whitespace_buffer.push_str(n.as_str());
    //             continue;
    //         }
    //     }
    // }
}

impl<'i, 'r, 'h> Iterator for WhitespaceSkipIter<'i, 'r, 'h> {
    type Item = Match<'h>;
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let n = self.it.next()?;
            if !n.as_str().trim().is_empty() {
                return Some(n)
            }
        }
    }
}

trait PeekableTokens<'h> {
    fn next2(&mut self) -> Option<Match<'h>>;
    // fn peek2(&mut self, whitespace: &mut String) -> Option<&Match<'h>>;
}

impl<'i, 'r, 'h> PeekableTokens<'h> for WhitespaceSkipIter<'i, 'r, 'h> {
    fn next2(&mut self) -> Option<Match<'h>> {
        self.next()
    }
    // fn peek2(&mut self, whitespace: &mut String) -> Option<&Match<'h>> {
    //     self.peek(whitespace)
    // }
}

impl<'r, 'h> PeekableTokens<'h> for Peekable<Matches<'r, 'h>> {
    fn next2(&mut self) -> Option<Match<'h>> {
        self.next()
    }
    // fn peek2(&mut self, _whitespace: &mut String) -> Option<&Match<'h>> {
    //     self.peek()
    // }
}

trait StrPattern<'a> {
    fn check_eq(self, s: &'a str) -> bool;
}

impl<'a> StrPattern<'a> for &str {
    fn check_eq(self, s: &'a str) -> bool {
        self == s
    }
}

impl<'a, F> StrPattern<'a> for F
where
    F: FnOnce(&'a str) -> bool,
{
    fn check_eq(self, s: &'a str) -> bool {
        self(s)
    }
}

pub trait FileLookup {
    type Error: Display;
    fn read(&self, include_name: &str) -> Result<String, Self::Error>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct SystemFileLookup(PathBuf);

impl SystemFileLookup {
    pub fn new<P>(path: P) -> Self
    where
        PathBuf: From<P>,
    {
        Self(PathBuf::from(path))
    }
}

impl FileLookup for SystemFileLookup {
    type Error = std::io::Error;
    fn read(&self, include_name: &str) -> Result<String, Self::Error> {
        let path = self.0.join(include_name).canonicalize()?;
        fs::read_to_string(path)
    }
}


impl<K, V, S> FileLookup for HashMap<K, V, S>
where
    K: Borrow<str> + Eq + Hash,
    V: ToString,
    S: BuildHasher,
{
    type Error = String;
    fn read(&self, include_name: &str) -> Result<String, Self::Error> {
        Ok(self.get(include_name).ok_or_else(|| format!("File not cached: {}", include_name))?.to_string())
    }
}

impl Default for PreProcessor {
    fn default() -> Self {
        Self::new()
    }
}

impl PreProcessor {

    pub fn new() -> Self {
        Self {
            token_regex: RegexBuilder::new(r"(\\\r?\n|//[^\n]*|/\*(\*[^/]|[^*])*\*/|\$[^\(\n]+\([^\)]*\)|#[\w\-]+|\d+\.\d+|0x[0-9a-fA-F]+|0b[0-1]+|0o[0-7]+|\w+|>=|<=|==|!=|\|\||&&|\+=|-=|\*=|/=|>>|<<|\|=|&=|.)")
                .dot_matches_new_line(true)
                .build()
                .unwrap()
        }
    }

    /// Processes all of:
    /// #if, #ifdef, #ifndef
    /// #elif, #elifdef, #elifndef
    /// #else
    /// #endif
    /// #bc-include <file>
    /// #define NAME value
    /// #transforms(set = N, binding = N); - for view/proj
    /// #sampler(set = N, tex_binding = N, sampler_binding = N) name;
    /// $layout(...) - for easily allowing name-only layout bindings or explicit bindings
    ///
    /// removes syntax that older versions can't handle (set/binding on ins/outs)
    ///
    /// Pre-defines:
    /// VERTEX_ID - ("gl_VertexID", "VertexIndex")
    /// TARGET - ("MC_Legacy", "MC_Ubo", "MC_Modern", "APP_Wgpu")
    pub fn process<'a, 'h, I, K, V>(&self, source: &'h str, target: Target, vars: I, file_lookup: impl FileLookup) -> Result<String, ProcessError>
    where
        I: Iterator<Item = &'a (&'a K, &'a V)>,
        K: 'a + AsRef<str> + ?Sized,
        V: 'a + AsRef<str> + ?Sized,
    {
        let mut vars: HashMap<String, String> = vars.map(|(k, v)| (k.as_ref().to_string(), v.as_ref().to_string())).collect();

        let pre_def = [
            ("VERTEX_ID", target.vertex_id_name()),
            ("TARGET", target.get_name()),
            ("MC_Legacy", "0"),
            ("MC_Ubo", "1"),
            ("MC_Modern", "2"),
            ("APP_Wgpu", "3"),
        ];

        for (k, v) in pre_def.iter() {
            vars.insert(k.to_string(), v.to_string());
        }

        let mut tokens = self.token_regex.find_iter(source).peekable();

        let mut block_depth = 0;

        let mut out = Output {
            out: String::with_capacity(source.len()),
            skip_depth: None,
            stack: Vec::new(),
        };

        while let Some(token) = tokens.next() {
            let tk = token.as_str();
            match tk {
                "#define" => {
                    let mut skipper = WhitespaceSkipIter::new(&mut tokens, source);
                    let name_token = skipper.next().ok_or_else(|| Self::error(source, token, "Expected name after #define"))?;
                    let line = Self::take_line(source, &mut tokens, name_token.end(), &mut out);
                    if out.is_writing() {
                        vars.insert(name_token.as_str().to_string(), source[line].trim().to_string());
                    }
                }
                "#undefine" => {
                    let mut skipper = WhitespaceSkipIter::new(&mut tokens, source);
                    let name = skipper.next().ok_or_else(|| Self::error(source, token, "Expected name after #undefine"))?;
                    let name = name.as_str();
                    if out.is_writing() {
                        vars.remove(name);
                    }
                }
                "#if" | "#ifdef" | "#ifndef" => {
                    let mut skipper = WhitespaceSkipIter::new(&mut tokens, source);

                    let b = match tk {
                        "#if" => {
                            let line = Self::take_line(source, &mut tokens, token.end(), &mut out);
                            out.is_writing() && ifs::condition(&self.token_regex, source, &vars, line)?
                        }
                        "#ifdef" => {
                            let name = skipper.next().ok_or_else(|| Self::error(source, token, "Expected name after #ifdef"))?;
                            let name = name.as_str();
                            vars.contains_key(name)
                        }
                        "#ifndef" => {
                            let name = skipper.next().ok_or_else(|| Self::error(source, token, "Expected name after #ifndef"))?;
                            let name = name.as_str();
                            !vars.contains_key(name)
                        }
                        _ => unreachable!()
                    };
                    block_depth += 1;
                    // Safety:
                    // we just added 1 so it can't be 0
                    out.enter(unsafe { NonZeroUsize::new_unchecked(block_depth) }, b);

                }
                "#elif" => {
                    let line = Self::take_line(source, &mut tokens, token.end(), &mut out);
                    let b = out.is_pending(block_depth)
                        && ifs::condition(&self.token_regex, source, &vars, line)?;
                    out.branch(block_depth, false, b).map_err(|e| Self::error(source, token, e))?;
                }
                "#elifdef" | "#elifndef" => {
                    let mut skipper = WhitespaceSkipIter::new(&mut tokens, source);
                    let name = skipper.next().ok_or_else(|| Self::error(source, token, "Expected name after #elifdef"))?;
                    let name = name.as_str();
                    let defined = if tk == "#elifdef" {
                        vars.contains_key(name)
                    } else {
                        !vars.contains_key(name)
                    };
                    out.branch(block_depth, false, defined).map_err(|e| Self::error(source, token, e))?;
                }
                "#else" => out.branch(block_depth, true, true).map_err(|e| Self::error(source, token, e))?,
                "#endif" => {
                    if block_depth == 0 {
                        return Err(Self::error(source, token, "Expected #if before #endif"))
                    }
                    block_depth -= 1;
                    out.exit(block_depth);
                }
                "#bc-include" => {
                    let line = Self::take_line(source, &mut tokens, token.end(), &mut out);
                    let path = source[line].trim();
                    if out.is_writing() { // only look up files if the code is enabled, in case the existence of files is tied to variables
                        let content = file_lookup.read(path).map_err(|e| Self::error(source, token, e))?;
                        out.push(&content);
                    }
                }
                "#transforms" => {
                    let mut skipper = WhitespaceSkipIter::new(&mut tokens, source);
                    let lp = Self::tk(source, &mut skipper, token, "(", "'('")?;

                    let set = Self::tk(source, &mut skipper, lp, "set", "'set'")?;
                    let eq = Self::tk(source, &mut skipper, set, "=", "'='")?;
                    let (set, val_tk) = Self::int_tk(source, &mut skipper, eq)?;

                    let comma = Self::tk(source, &mut skipper, val_tk, ",", "','")?;

                    let binding = Self::tk(source, &mut skipper, comma, "binding", "'binding'")?;
                    let eq = Self::tk(source, &mut skipper, binding, "=", "'='")?;
                    let (binding, val_tk) = Self::int_tk(source, &mut skipper, eq)?;

                    let _rp = Self::tk(source, &mut skipper, val_tk, ")", "')'")?;

                    // TODO
                    println!("TODO: #transforms: set={}, binding={}", set, binding);
                    let output = match target {
                        Target::Wgpu => {
                            format!(
                                "layout(std140, set = {set}, binding = {binding}) uniform DynamicTranbsforms {{ mat4 ModelViewMat; }}; layout(std140, set = {set}, binding = {}) Projection {{ mat4 ProjMat; }};",
                                binding + 1
                            )
                        }
                        Target::Minecraft(m) => match m {
                            MinecraftVersion::Legacy => {
                                "uniform mat4 ModelViewMat; uniform mat4 ProjMat;".to_string()
                            }
                            MinecraftVersion::Ubo => {
                                "#moj_import <minecraft:dynamictransforms.glsl>\n#moj_import <minecraft:projection.glsl>".to_string()
                            }
                            MinecraftVersion::Modern => {
                                "#include <minecraft:dynamictransforms.glsl>\n#include <minecraft:projection.glsl>".to_string()
                            }
                        }
                    };
                    out.push(&output);

                }
                "#sampler" => {
                    let mut skipper = WhitespaceSkipIter::new(&mut tokens, source);
                    let lp = Self::tk(source, &mut skipper, token, "(", "'('")?;

                    let set = Self::tk(source, &mut skipper, lp, "set", "'set'")?;
                    let eq = Self::tk(source, &mut skipper, set, "=", "'='")?;
                    let (set, val_tk) = Self::int_tk(source, &mut skipper, eq)?;

                    let comma = Self::tk(source, &mut skipper, val_tk, ",", "','")?;

                    let binding = Self::tk(source, &mut skipper, comma, "tex", "'tex'")?;
                    let eq = Self::tk(source, &mut skipper, binding, "=", "'='")?;
                    let (tex_binding, val_tk) = Self::int_tk(source, &mut skipper, eq)?;

                    let comma = Self::tk(source, &mut skipper, val_tk, ",", "','")?;

                    let binding = Self::tk(source, &mut skipper, comma, "sampler", "'sampler'")?;
                    let eq = Self::tk(source, &mut skipper, binding, "=", "'='")?;
                    let (sampler_binding, val_tk) = Self::int_tk(source, &mut skipper, eq)?;

                    let rp = Self::tk(source, &mut skipper, val_tk, ")", "')'")?;

                    let name = skipper.next().ok_or_else(|| Self::error(source, rp, "Unexpected EOF after #sampler(...)"))?;
                    let _semi = Self::tk(source, &mut skipper, name, ";", "';'");
                    let name = name.as_str();

                    // TODO
                    println!("TODO: #sampler: set={}, tex={}, sampler={}, name={}", set, tex_binding, sampler_binding, name);
                    let output = match target {
                        Target::Wgpu => {
                            vars.insert(name.to_string(), format!("sampler2D({name}_tex, {name}_sampler)"));
                            format!(
                                "layout(set = {set}, binding = {tex_binding}) uniform texture2D {name}_tex; layout(set = {set}, binding = {sampler_binding}) uniform sampler {name}_sampler;"
                            )
                        }
                        Target::Minecraft(_) => format!("uniform sampler2D {name};")
                    };
                    out.push(&output);
                }
                layout if layout.starts_with("$layout(") && layout.ends_with(')') => {
                    let (_, args_rp) = layout.split_once('(').unwrap();
                    let (args, _) = args_rp.split_once(')').unwrap();
                    if !target.layout_by_name() {
                        out.push(&format!("layout({args})"))
                    } else {
                        while let Some(n) = tokens.peek() && n.as_str() == " " {
                            let _ = tokens.next();
                        }
                    }
                }
                _ => match vars.get(tk) {
                    Some(repl) => out.push(&repl.replace("\\\r\n", " ").replace("\\\n", " ")),
                    None => out.push(tk),
                },
            }
        }

        Ok(out.out)
    }

    /// attempts to parse an integer from the next token.
    fn int_tk<'h>(source: &'h str, tokens: &mut impl PeekableTokens<'h>, previous: Match<'h>) -> Result<(i64, Match<'h>), ProcessError> {
        let tk = Self::tk(source, tokens, previous, |s: &str| s.starts_with(|c: char| c.is_ascii_digit()) && !s.contains("."), "integer")?;
        Ok((tk.as_str().parse().map_err(|e| Self::error(source, tk, e))?, tk))
    }

    // /// attempts to parse a float from the next token.
    // fn float_tk<'h>(source: &'h str, tokens: &mut impl PeekableTokens<'h>, previous: Match<'h>) -> Result<(f64, Match<'h>), ProcessError> {
    //     let tk = Self::tk(source, tokens, previous, |s: &str| s.starts_with(|c: char| c.is_ascii_digit()), "float")?;
    //     Ok((tk.as_str().parse().map_err(|e| Self::error(source, tk, e))?, tk))
    // }

    // /// attempts to parse a boolean from the next token.
    // fn bool_tk<'h>(source: &'h str, tokens: &mut impl PeekableTokens<'h>, previous: Match<'h>) -> Result<(bool, Match<'h>), ProcessError> {
    //     let tk = Self::tk(source, tokens, previous, |s: &str| s == "true" || s == "false", "boolean")?;
    //     Ok((tk.as_str().parse().map_err(|e| Self::error(source, tk, e))?, tk))
    // }

    fn tk<'h>(source: &'h str, tokens: &mut impl PeekableTokens<'h>, previous: Match<'h>, eq: impl StrPattern<'h>, expected: &str) -> Result<Match<'h>, ProcessError> {
        let Some(tok) = tokens.next2() else {
            return Err(Self::error(source, previous, format!("Unexpected EOF after '{}'", previous.as_str())));
        };
        if eq.check_eq(tok.as_str()) {
            Ok(tok)
        } else {
            Err(Self::error(source, tok, format!("Expected {}, got `{}`", expected, tok.as_str())))
        }
    }

    /// Example:
    /// Self::error_span("#sampler(0, 3)", 9..10, "Expected 'set'")
    ///
    /// ```text
    /// Error:
    ///
    /// #sampler(0, 3)
    ///          ^
    ///
    /// Expected 'set'
    /// ```
    fn error_span(source: &str, span: impl RangeBounds<usize>, message: impl Display) -> ProcessError {
        let start = match span.start_bound() {
            Bound::Unbounded => 0,
            Bound::Included(i) => *i,
            Bound::Excluded(e) => e.saturating_add(1)
        };
        let end = match span.end_bound() {
            Bound::Unbounded => source.len(),
            Bound::Included(i) => i.saturating_add(1),
            Bound::Excluded(e) => *e,
        };
        let underlined = underline(source, start, end);
        ProcessError::String(format!("Error:\n\n{}\n\n{}", underlined, message))
    }

    /// Shorthand for error_span, but uses a token's span.
    fn error<'h>(source: &'h str, token: Match<'h>, message: impl Display) -> ProcessError {
        Self::error_span(source, token.range(), message)
    }


    /// skips until the next newline, returning the skipped substring.
    /// The substring will not end with the newline
    fn take_line(source: &str, tokens: &mut Peekable<Matches>, start: usize, out: &mut Output) -> Range<usize> {
        let mut end = start;
        while let Some(t) = tokens.next_if(|t| t.as_str() != "\n" && !t.as_str().starts_with("//")) {
            end = t.end();
        }
        out.push(&"\n".repeat(source[start..end].matches('\n').count()));
        start..end
    }

}



#[cfg(test)]
mod tests {
    use crate::shader_processor::{PreProcessor, SystemFileLookup, Target};

    const TEST_SHADER: &str = r##"
#version 330 core

#define SOMETHING 5
#define OTHER 4 +
#define WHAT == 7

#ifdef SOMETHING
const A = 5;
#elifdef IDK
const B = 9;
#else
const C = 8;
#endif

#transforms(set = 0, binding = 0)
#sampler(set = 0, tex = 1, sampler = 2) texture_atlas;
layout(set = 0, location = 1) uniform vec4 clipping_plane;

void main() {
    int x = OTHER SOMETHING;

    gl_Position = vec4(vec3(float(x)), 1.0);
}

#if [7 WHAT]
void hello() {
    int x = SOMETHING;
}
#endif

"##;

    #[test]
    fn feature_tests() {
        let processor = PreProcessor::new();

        let vars: &[(&str, &str)] = &[
            //("IDK", "5")
        ];

        let shader = processor.process(
            TEST_SHADER,
            Target::Wgpu,
            vars.iter(),
            SystemFileLookup::new("./")
        ).unwrap();

        println!("Output shader:\n\n```{}```", shader);
    }
}

