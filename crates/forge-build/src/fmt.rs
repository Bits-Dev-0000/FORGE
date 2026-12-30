use crate::eval::format_number;
use crate::parser::{BinOp, Expr, FnDef, Item, Module, Stmt, UnOp};

pub fn format_module(module: &Module) -> String {
    let mut out = String::new();
    for (i, item) in module.items.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        match item {
            Item::Fn(f) => fmt_fn(f, &mut out),
            Item::Stmt(s) => {
                fmt_stmt(s, 0, &mut out);
            }
        }
    }
    out
}

fn indent(level: usize) -> String {
    "    ".repeat(level)
}

fn fmt_fn(f: &FnDef, out: &mut String) {
    for d in &f.doc {
        if d.is_empty() {
            out.push_str("///\n");
        } else {
            out.push_str(&format!("/// {d}\n"));
        }
    }
    out.push_str(&format!("fn {}({}) {{\n", f.name, f.params.join(", ")));
    for s in &f.body {
        fmt_stmt(s, 1, out);
    }
    out.push_str("}\n");
}

fn fmt_stmt(s: &Stmt, level: usize, out: &mut String) {
    let pad = indent(level);
    match s {
        Stmt::Let(name, e) => out.push_str(&format!("{pad}let {name} = {};\n", fmt_expr(e, 0))),
        Stmt::Assign(name, e) => out.push_str(&format!("{pad}{name} = {};\n", fmt_expr(e, 0))),
        Stmt::Expr(e) => out.push_str(&format!("{pad}{};\n", fmt_expr(e, 0))),
        Stmt::Return(None) => out.push_str(&format!("{pad}return;\n")),
        Stmt::Return(Some(e)) => {
            out.push_str(&format!("{pad}return {};\n", fmt_expr(e, 0)));
        }
        Stmt::If(cond, then, els) => {
            out.push_str(&format!("{pad}if {} {{\n", fmt_expr(cond, 0)));
            for s in then {
                fmt_stmt(s, level + 1, out);
            }
            match els {
                None => out.push_str(&format!("{pad}}}\n")),
                Some(els) if matches!(els.as_slice(), [Stmt::If(..)]) => {
                    let mut nested = String::new();
                    fmt_stmt(&els[0], level, &mut nested);
                    out.push_str(&format!("{pad}}} else {}", nested.trim_start_matches(&pad)));
                }
                Some(els) => {
                    out.push_str(&format!("{pad}}} else {{\n"));
                    for s in els {
                        fmt_stmt(s, level + 1, out);
                    }
                    out.push_str(&format!("{pad}}}\n"));
                }
            }
        }
        Stmt::While(cond, body) => {
            out.push_str(&format!("{pad}while {} {{\n", fmt_expr(cond, 0)));
            for s in body {
                fmt_stmt(s, level + 1, out);
            }
            out.push_str(&format!("{pad}}}\n"));
        }
    }
}

fn prec(op: BinOp) -> u8 {
    match op {
        BinOp::Or => 1,
        BinOp::And => 2,
        BinOp::Eq | BinOp::NotEq => 3,
        BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq => 4,
        BinOp::Add | BinOp::Sub => 5,
        BinOp::Mul | BinOp::Div | BinOp::Rem => 6,
    }
}

fn op_str(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::Eq => "==",
        BinOp::NotEq => "!=",
        BinOp::Lt => "<",
        BinOp::LtEq => "<=",
        BinOp::Gt => ">",
        BinOp::GtEq => ">=",
        BinOp::And => "&&",
        BinOp::Or => "||",
    }
}

/// `parent_prec` is the precedence of the enclosing context; 0 means top level.
fn fmt_expr(e: &Expr, parent_prec: u8) -> String {
    match e {
        Expr::Number(n) => format_number(*n),
        Expr::Str(s) => {
            let mut out = String::from("\"");
            for c in s.chars() {
                match c {
                    '\\' => out.push_str("\\\\"),
                    '"' => out.push_str("\\\""),
                    '\n' => out.push_str("\\n"),
                    '\t' => out.push_str("\\t"),
                    '\r' => out.push_str("\\r"),
                    other => out.push(other),
                }
            }
            out.push('"');
            out
        }
        Expr::Bool(b) => b.to_string(),
        Expr::Ident(name) => name.clone(),
        Expr::Call(name, args) => {
            let args: Vec<String> = args.iter().map(|a| fmt_expr(a, 0)).collect();
            format!("{name}({})", args.join(", "))
        }
        Expr::Unary(op, inner) => {
            let s = match op {
                UnOp::Neg => format!("-{}", fmt_expr(inner, 7)),
                UnOp::Not => format!("!{}", fmt_expr(inner, 7)),
            };
            if parent_prec > 7 { format!("({s})") } else { s }
        }
        Expr::Binary(op, l, r) => {
            let p = prec(*op);
            let ls = fmt_expr(l, p);
            let rs = fmt_expr(r, p + 1);
            let s = format!("{ls} {} {rs}", op_str(*op));
            if parent_prec > p { format!("({s})") } else { s }
        }
    }
}
