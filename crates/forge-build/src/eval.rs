use crate::parser::{BinOp, Expr, FnDef, Item, Module, Stmt, UnOp};
use forge_core::{Error, Result};
use std::collections::HashMap;

const STEP_LIMIT: usize = 2_000_000;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    Str(String),
    Bool(bool),
    Unit,
}

impl Value {
    fn display(&self) -> String {
        match self {
            Value::Number(n) => format_number(*n),
            Value::Str(s) => s.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Unit => "unit".into(),
        }
    }
}

pub fn format_number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

enum Flow {
    Normal,
    Return(Value),
}

pub struct Interp {
    fns: HashMap<String, FnDef>,
    scopes: Vec<HashMap<String, Value>>,
    steps: usize,
}

impl Interp {
    pub fn new(module: &Module) -> Self {
        let mut fns = HashMap::new();
        for item in &module.items {
            if let Item::Fn(f) = item {
                fns.insert(f.name.clone(), f.clone());
            }
        }
        Interp { fns, scopes: vec![HashMap::new()], steps: 0 }
    }

    fn tick(&mut self) -> Result<()> {
        self.steps += 1;
        if self.steps > STEP_LIMIT {
            Err(Error("execution limit exceeded (possible infinite loop)".into()))
        } else {
            Ok(())
        }
    }

    fn run_top_level(&mut self, module: &Module) -> Result<()> {
        for item in &module.items {
            if let Item::Stmt(s) = item {
                if let Flow::Return(_) = self.exec_stmt(s)? {
                    return Err(Error("`return` outside of a function".into()));
                }
            }
        }
        Ok(())
    }

    pub fn call(&mut self, name: &str, args: Vec<Value>) -> Result<Value> {
        if name == "print" {
            let parts: Vec<String> = args.iter().map(Value::display).collect();
            println!("{}", parts.join(" "));
            return Ok(Value::Unit);
        }
        if name == "assert" {
            let ok = match args.first() {
                Some(Value::Bool(b)) => *b,
                _ => return Err(Error("assert expects a boolean condition".into())),
            };
            if !ok {
                let msg = args.get(1).map(Value::display).unwrap_or_else(|| "assertion failed".into());
                return Err(Error(msg));
            }
            return Ok(Value::Unit);
        }
        if name == "len" {
            return match args.as_slice() {
                [Value::Str(s)] => Ok(Value::Number(s.chars().count() as f64)),
                _ => Err(Error("len expects one string argument".into())),
            };
        }
        if name == "str" {
            return match args.as_slice() {
                [v] => Ok(Value::Str(v.display())),
                _ => Err(Error("str expects one argument".into())),
            };
        }

        let f = self.fns.get(name).cloned().ok_or_else(|| Error(format!("unknown function `{name}`")))?;
        if f.params.len() != args.len() {
            return Err(Error(format!(
                "`{name}` expects {} argument(s), got {}",
                f.params.len(),
                args.len()
            )));
        }
        let mut scope = HashMap::new();
        for (p, a) in f.params.iter().zip(args) {
            scope.insert(p.clone(), a);
        }
        self.scopes.push(scope);
        let flow = self.exec_block(&f.body);
        self.scopes.pop();
        match flow? {
            Flow::Return(v) => Ok(v),
            Flow::Normal => Ok(Value::Unit),
        }
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<Flow> {
        for s in stmts {
            if let Flow::Return(v) = self.exec_stmt(s)? {
                return Ok(Flow::Return(v));
            }
        }
        Ok(Flow::Normal)
    }

    fn exec_stmt(&mut self, stmt: &Stmt) -> Result<Flow> {
        self.tick()?;
        match stmt {
            Stmt::Let(name, expr) => {
                let v = self.eval(expr)?;
                self.scopes.last_mut().unwrap().insert(name.clone(), v);
                Ok(Flow::Normal)
            }
            Stmt::Assign(name, expr) => {
                let v = self.eval(expr)?;
                for scope in self.scopes.iter_mut().rev() {
                    if scope.contains_key(name) {
                        scope.insert(name.clone(), v);
                        return Ok(Flow::Normal);
                    }
                }
                Err(Error(format!("assignment to undefined variable `{name}`")))
            }
            Stmt::Expr(expr) => {
                self.eval(expr)?;
                Ok(Flow::Normal)
            }
            Stmt::If(cond, then, els) => {
                if self.cond(cond)? {
                    self.scopes.push(HashMap::new());
                    let flow = self.exec_block(then);
                    self.scopes.pop();
                    flow
                } else if let Some(els) = els {
                    self.scopes.push(HashMap::new());
                    let flow = self.exec_block(els);
                    self.scopes.pop();
                    flow
                } else {
                    Ok(Flow::Normal)
                }
            }
            Stmt::While(cond, body) => {
                while self.cond(cond)? {
                    self.tick()?;
                    self.scopes.push(HashMap::new());
                    let flow = self.exec_block(body);
                    self.scopes.pop();
                    if let Flow::Return(v) = flow? {
                        return Ok(Flow::Return(v));
                    }
                }
                Ok(Flow::Normal)
            }
            Stmt::Return(expr) => {
                let v = match expr {
                    Some(e) => self.eval(e)?,
                    None => Value::Unit,
                };
                Ok(Flow::Return(v))
            }
        }
    }

    fn cond(&mut self, expr: &Expr) -> Result<bool> {
        match self.eval(expr)? {
            Value::Bool(b) => Ok(b),
            other => Err(Error(format!(
                "condition must be a boolean, got {}",
                other.display()
            ))),
        }
    }

    fn eval(&mut self, expr: &Expr) -> Result<Value> {
        self.tick()?;
        match expr {
            Expr::Number(n) => Ok(Value::Number(*n)),
            Expr::Str(s) => Ok(Value::Str(s.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Ident(name) => {
                for scope in self.scopes.iter().rev() {
                    if let Some(v) = scope.get(name) {
                        return Ok(v.clone());
                    }
                }
                Err(Error(format!("undefined variable `{name}`")))
            }
            Expr::Unary(op, e) => {
                let v = self.eval(e)?;
                match (op, v) {
                    (UnOp::Neg, Value::Number(n)) => Ok(Value::Number(-n)),
                    (UnOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                    _ => Err(Error("invalid operand for unary operator".into())),
                }
            }
            Expr::Binary(BinOp::And, l, r) => {
                let a = self.cond(l)?;
                if !a {
                    return Ok(Value::Bool(false));
                }
                Ok(Value::Bool(self.cond(r)?))
            }
            Expr::Binary(BinOp::Or, l, r) => {
                let a = self.cond(l)?;
                if a {
                    return Ok(Value::Bool(true));
                }
                Ok(Value::Bool(self.cond(r)?))
            }
            Expr::Binary(op, l, r) => {
                let a = self.eval(l)?;
                let b = self.eval(r)?;
                self.binary(*op, a, b)
            }
            Expr::Call(name, args) => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(a)?);
                }
                self.call(name, vals)
            }
        }
    }

    fn binary(&self, op: BinOp, a: Value, b: Value) -> Result<Value> {
        use Value::{Number, Str};
        match op {
            BinOp::Add => match (a, b) {
                (Number(x), Number(y)) => Ok(Number(x + y)),
                (Str(x), Str(y)) => Ok(Str(x + &y)),
                _ => Err(Error("`+` expects two numbers or two strings".into())),
            },
            BinOp::Sub => num2(a, b, "`-`", |x, y| x - y),
            BinOp::Mul => num2(a, b, "`*`", |x, y| x * y),
            BinOp::Div => num2(a, b, "`/`", |x, y| x / y),
            BinOp::Rem => {
                if let (Number(x), Number(y)) = (&a, &b) {
                    if *y == 0.0 {
                        return Err(Error("division by zero".into()));
                    }
                    return Ok(Number(x % y));
                }
                Err(Error("`%` expects two numbers".into()))
            }
            BinOp::Eq => Ok(Value::Bool(a == b)),
            BinOp::NotEq => Ok(Value::Bool(a != b)),
            BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq => match (&a, &b) {
                (Number(x), Number(y)) => {
                    let r = match op {
                        BinOp::Lt => x < y,
                        BinOp::LtEq => x <= y,
                        BinOp::Gt => x > y,
                        _ => x >= y,
                    };
                    Ok(Value::Bool(r))
                }
                (Str(x), Str(y)) => {
                    let r = match op {
                        BinOp::Lt => x < y,
                        BinOp::LtEq => x <= y,
                        BinOp::Gt => x > y,
                        _ => x >= y,
                    };
                    Ok(Value::Bool(r))
                }
                _ => Err(Error("comparison expects two numbers or two strings".into())),
            },
            BinOp::And | BinOp::Or => unreachable!("short-circuit ops handled in eval"),
        }
    }
}

fn num2(a: Value, b: Value, op: &str, f: impl Fn(f64, f64) -> f64) -> Result<Value> {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            if op == "`/`" && y == 0.0 {
                return Err(Error("division by zero".into()));
            }
            Ok(Value::Number(f(x, y)))
        }
        _ => Err(Error(format!("{op} expects two numbers"))),
    }
}

/// Execute top-level statements, then call `main` with no arguments.
pub fn run_main(module: &Module) -> Result<()> {
    let mut interp = Interp::new(module);
    interp.run_top_level(module)?;
    if !interp.fns.contains_key("main") {
        return Err(Error("no `main` function found in entry file".into()));
    }
    interp.call("main", Vec::new())?;
    Ok(())
}

/// Execute top-level statements, then call the named function (used by the test runner).
pub fn run_function(module: &Module, name: &str) -> Result<()> {
    let mut interp = Interp::new(module);
    interp.run_top_level(module)?;
    interp.call(name, Vec::new())?;
    Ok(())
}

/// Names of zero-argument functions whose name starts with `test_`.
pub fn test_functions(module: &Module) -> Vec<String> {
    module
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Fn(f) if f.name.starts_with("test_") => Some(f.name.clone()),
            _ => None,
        })
        .collect()
}
