use std::collections::HashMap;
use std::fmt::Display;
use std::iter::Peekable;
use std::ops::Range;
use std::vec::IntoIter;
use regex::Regex;
use crate::shader_processor::{PreProcessor, ProcessError};

type Span = Range<usize>;
type Result<T> = std::result::Result<T, ProcessError>;

/// Evaluates the condition of an `#if`/`#elif` found at `source[range]`.
pub(super) fn condition<'a>(
    regex: &Regex,
    source: &'a str,
    vars: &HashMap<&'a str, &'a str>,
    range: Span,
) -> Result<bool> {
    let cx = Evaluator { regex, source, vars };
    let start = range.start;
    let tokens = cx.lex(&source[range.clone()], |s| s.start + start..s.end + start);
    let expr = cx.parse(tokens, range.end..range.end)?;
    Ok(cx.eval(&expr, &mut Vec::new())?.truthy())
}

#[derive(Clone)]
struct Token<'a> {
    text: &'a str,
    /// Where to point errors. Expanded tokens point at the use site.
    span: Span,
}

#[derive(Copy, Clone)]
enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl Value {
    fn truthy(self) -> bool {
        match self {
            Self::Int(i) => i != 0,
            Self::Float(f) => f != 0.0,
            Self::Bool(b) => b,
        }
    }

    fn as_int(self) -> Option<i64> {
        match self {
            Self::Int(i) => Some(i),
            Self::Bool(b) => Some(b.into()),
            Self::Float(_) => None,
        }
    }

    fn as_float(self) -> f64 {
        match self {
            Self::Int(i) => i as f64,
            Self::Float(f) => f,
            Self::Bool(b) => u8::from(b).into(),
        }
    }

    fn number(text: &str) -> Option<Self> {
        for (prefix, radix) in [("0x", 16), ("0b", 2), ("0o", 8)] {
            if let Some(digits) = text.strip_prefix(prefix) {
                return i64::from_str_radix(digits, radix).ok().map(Self::Int);
            }
        }
        if text.contains('.') {
            text.parse().ok().map(Self::Float)
        } else {
            text.parse().ok().map(Self::Int)
        }
    }
}

#[derive(Copy, Clone)]
enum UnaryOp {
    Not,
    Neg,
    BitNot,
}

#[derive(Copy, Clone, PartialEq)]
enum BinaryOp {
    Or, And,
    BitOr, BitXor, BitAnd,
    Eq, Ne, Lt, Le, Gt, Ge,
    Shl, Shr,
    Add, Sub, Mul, Div, Mod,
}

impl BinaryOp {
    /// The operator and its precedence (higher binds tighter), matching C.
    fn from_token(text: &str) -> Option<(Self, u8)> {
        Some(match text {
            "||" => (Self::Or, 1),
            "&&" => (Self::And, 2),
            "|" => (Self::BitOr, 3),
            "^" => (Self::BitXor, 4),
            "&" => (Self::BitAnd, 5),
            "==" => (Self::Eq, 6),
            "!=" => (Self::Ne, 6),
            "<" => (Self::Lt, 7),
            "<=" => (Self::Le, 7),
            ">" => (Self::Gt, 7),
            ">=" => (Self::Ge, 7),
            "<<" => (Self::Shl, 8),
            ">>" => (Self::Shr, 8),
            "+" => (Self::Add, 9),
            "-" => (Self::Sub, 9),
            "*" => (Self::Mul, 10),
            "/" => (Self::Div, 10),
            "%" => (Self::Mod, 10),
            _ => return None,
        })
    }

    /// `None` on a type error, division by zero or overflow.
    /// `And`/`Or` short-circuit, so they're handled in `eval` instead.
    fn apply(self, a: Value, b: Value) -> Option<Value> {
        use Value::{Bool, Float, Int};

        if matches!(a, Float(_)) || matches!(b, Float(_)) {
            let (a, b) = (a.as_float(), b.as_float());
            return Some(match self {
                Self::Eq => Bool(a == b),
                Self::Ne => Bool(a != b),
                Self::Lt => Bool(a < b),
                Self::Le => Bool(a <= b),
                Self::Gt => Bool(a > b),
                Self::Ge => Bool(a >= b),
                Self::Add => Float(a + b),
                Self::Sub => Float(a - b),
                Self::Mul => Float(a * b),
                Self::Div => Float(a / b),
                Self::Mod => Float(a % b),
                _ => return None,
            });
        }

        let (a, b) = (a.as_int()?, b.as_int()?);
        let shift = || u32::try_from(b).ok();
        match self {
            Self::Eq => Some(Bool(a == b)),
            Self::Ne => Some(Bool(a != b)),
            Self::Lt => Some(Bool(a < b)),
            Self::Le => Some(Bool(a <= b)),
            Self::Gt => Some(Bool(a > b)),
            Self::Ge => Some(Bool(a >= b)),
            Self::BitOr => Some(Int(a | b)),
            Self::BitXor => Some(Int(a ^ b)),
            Self::BitAnd => Some(Int(a & b)),
            Self::Shl => shift().and_then(|b| a.checked_shl(b)).map(Int),
            Self::Shr => shift().and_then(|b| a.checked_shr(b)).map(Int),
            Self::Add => a.checked_add(b).map(Int),
            Self::Sub => a.checked_sub(b).map(Int),
            Self::Mul => a.checked_mul(b).map(Int),
            Self::Div => a.checked_div(b).map(Int),
            Self::Mod => a.checked_rem(b).map(Int),
            Self::And | Self::Or => None,
        }
    }
}

enum Expr<'a> {
    Value(Value),
    Name(Token<'a>),
    Defined(&'a str),
    /// `[ ... ]`: expanded textually, then parsed.
    Splice(Vec<Token<'a>>, Span),
    Unary(UnaryOp, Box<Self>, Span),
    Binary(BinaryOp, Box<[Self; 2]>, Span),
}

fn is_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_alphabetic() || c == '_')
}

fn is_trivia(text: &str) -> bool {
    text.trim().is_empty()
        || ["//", "/*", "\\\n", "\\\r"].iter().any(|p| text.starts_with(p))
}

struct Evaluator<'c, 'a> {
    regex: &'c Regex,
    source: &'a str,
    vars: &'c HashMap<&'a str, &'a str>,
}

impl<'c, 'a> Evaluator<'c, 'a> {
    fn error(&self, span: Span, message: impl Display) -> ProcessError {
        PreProcessor::error_span(self.source, span, message)
    }

    fn lex(&self, text: &'a str, span: impl Fn(Span) -> Span) -> Vec<Token<'a>> {
        self.regex
            .find_iter(text)
            .filter(|m| !is_trivia(m.as_str()))
            .map(|m| Token { text: m.as_str(), span: span(m.range()) })
            .collect()
    }

    fn parse(&self, tokens: Vec<Token<'a>>, end: Span) -> Result<Expr<'a>> {
        let mut parser = Parser { cx: self, tokens: tokens.into_iter().peekable(), end };
        let expr = parser.binary(0)?;
        match parser.tokens.next() {
            None => Ok(expr),
            Some(t) => Err(self.error(t.span, format!("Unexpected `{}`", t.text))),
        }
    }

    /// Runs `f` as part of expanding `name`, rejecting recursive definitions.
    fn expanding<T>(
        &self,
        name: &Token<'a>,
        active: &mut Vec<&'a str>,
        f: impl FnOnce(&mut Vec<&'a str>) -> Result<T>,
    ) -> Result<T> {
        if active.contains(&name.text) {
            let message = format!("`{}` expands to itself", name.text);
            return Err(self.error(name.span.clone(), message));
        }
        active.push(name.text);
        let result = f(active);
        active.pop();
        result.map_err(|ProcessError::String(m)| {
            ProcessError::String(format!("{m}\nwhile expanding `{}`", name.text))
        })
    }

    fn expand(
        &self,
        tokens: Vec<Token<'a>>,
        active: &mut Vec<&'a str>,
        out: &mut Vec<Token<'a>>,
    ) -> Result<()> {
        let mut tokens = tokens.into_iter();
        while let Some(token) = tokens.next() {
            if token.text == "defined" {
                out.push(token);
                out.extend(tokens.by_ref().take(3)); // `(NAME)` stays unexpanded
            } else if let Some(&value) = self.vars.get(token.text) {
                self.expanding(&token, active, |active| {
                    let inner = self.lex(value, |_| token.span.clone());
                    self.expand(inner, active, out)
                })?;
            } else {
                out.push(token);
            }
        }
        Ok(())
    }

    fn eval(&self, expr: &Expr<'a>, active: &mut Vec<&'a str>) -> Result<Value> {
        match expr {
            Expr::Value(value) => Ok(*value),
            Expr::Defined(name) => Ok(Value::Bool(self.vars.contains_key(name))),
            Expr::Name(name) => {
                let Some(&value) = self.vars.get(name.text) else {
                    let message = format!("`{}` is not defined", name.text);
                    return Err(self.error(name.span.clone(), message));
                };
                self.expanding(name, active, |active| {
                    let tokens = self.lex(value, |_| name.span.clone());
                    let expr = self.parse(tokens, name.span.clone())?;
                    self.eval(&expr, active)
                })
            }
            Expr::Splice(tokens, span) => {
                let mut expanded = Vec::new();
                self.expand(tokens.clone(), active, &mut expanded)?;
                let expr = self.parse(expanded, span.clone())?;
                self.eval(&expr, active)
            }
            Expr::Unary(op, inner, span) => {
                let v = self.eval(inner, active)?;
                let result = match op {
                    UnaryOp::Not => Some(Value::Bool(!v.truthy())),
                    UnaryOp::BitNot => v.as_int().map(|i| Value::Int(!i)),
                    UnaryOp::Neg => match v {
                        Value::Float(f) => Some(Value::Float(-f)),
                        _ => v.as_int().and_then(i64::checked_neg).map(Value::Int),
                    },
                };
                result.ok_or_else(|| self.error(span.clone(), "Invalid operand"))
            }
            Expr::Binary(op, sides, span) => {
                let [lhs, rhs] = &**sides;
                let a = self.eval(lhs, active)?;
                if matches!(op, BinaryOp::And | BinaryOp::Or) {
                    // `||` stops on true, `&&` stops on false
                    if a.truthy() == (*op == BinaryOp::Or) {
                        return Ok(Value::Bool(a.truthy()));
                    }
                    return Ok(Value::Bool(self.eval(rhs, active)?.truthy()));
                }
                let b = self.eval(rhs, active)?;
                op.apply(a, b).ok_or_else(|| {
                    self.error(span.clone(), "Invalid operands, division by zero or overflow")
                })
            }
        }
    }
}

struct Parser<'e, 'c, 'a> {
    cx: &'e Evaluator<'c, 'a>,
    tokens: Peekable<IntoIter<Token<'a>>>,
    end: Span,
}

impl<'a> Parser<'_, '_, 'a> {
    fn next(&mut self) -> Result<Token<'a>> {
        self.tokens
            .next()
            .ok_or_else(|| self.cx.error(self.end.clone(), "Unexpected end of expression"))
    }

    fn expect(&mut self, text: &str) -> Result<()> {
        let token = self.next()?;
        if token.text == text {
            Ok(())
        } else {
            let message = format!("Expected `{text}`, got `{}`", token.text);
            Err(self.cx.error(token.span, message))
        }
    }

    fn binary(&mut self, min_precedence: u8) -> Result<Expr<'a>> {
        let mut lhs = self.unary()?;
        while let Some((op, precedence)) =
            self.tokens.peek().and_then(|t| BinaryOp::from_token(t.text))
        {
            if precedence < min_precedence {
                break;
            }
            let span = self.next()?.span;
            let rhs = self.binary(precedence + 1)?;
            lhs = Expr::Binary(op, Box::new([lhs, rhs]), span);
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Result<Expr<'a>> {
        let token = self.next()?;
        let op = match token.text {
            "!" => UnaryOp::Not,
            "-" => UnaryOp::Neg,
            "~" => UnaryOp::BitNot,
            _ => return self.primary(token),
        };
        Ok(Expr::Unary(op, Box::new(self.unary()?), token.span))
    }

    fn primary(&mut self, token: Token<'a>) -> Result<Expr<'a>> {
        match token.text {
            "(" => {
                let expr = self.binary(0)?;
                self.expect(")")?;
                Ok(expr)
            }
            "[" => self.splice(token.span),
            "true" => Ok(Expr::Value(Value::Bool(true))),
            "false" => Ok(Expr::Value(Value::Bool(false))),
            "defined" => {
                self.expect("(")?;
                let name = self.next()?;
                if !is_name(name.text) {
                    return Err(self.cx.error(name.span, "Expected a name"));
                }
                self.expect(")")?;
                Ok(Expr::Defined(name.text))
            }
            text if text.starts_with(|c: char| c.is_ascii_digit()) => Value::number(text)
                .map(Expr::Value)
                .ok_or_else(|| self.cx.error(token.span, "Invalid number")),
            text if is_name(text) => Ok(Expr::Name(token)),
            text => Err(self.cx.error(token.span, format!("Unexpected `{text}`"))),
        }
    }

    fn splice(&mut self, open: Span) -> Result<Expr<'a>> {
        let mut inner = Vec::new();
        let mut depth = 0;
        loop {
            let token = self.next()?;
            match token.text {
                "]" if depth == 0 => {
                    return Ok(Expr::Splice(inner, open.start..token.span.end));
                }
                "[" => depth += 1,
                "]" => depth -= 1,
                _ => {}
            }
            inner.push(token);
        }
    }
}