use std::{collections::HashMap, io::Read};

use colorful::Colorful;

use crate::{
    interpreter::{
        env::Environment,
        number::{FloatingPoint, Number},
        value::{Function, Value},
    },
    lexer::lexer::Lexer,
    parser::{
        op::{prec, OpAssoc, OpHandler, OpPos, OpSignature, Operator, RuntimeOpHandler},
        parser::Parser,
    },
    stdlib::arithmetic,
    type_checker::{
        checker::TypeChecker,
        types::{std_types, GetType, Type, TypeTrait},
    },
    util::{
        error::{BaseErrorExt, LineInfo},
        str::Str,
    },
};

use super::{logical, system};

pub struct Initializer {
    operators: Vec<Operator>,
    types: HashMap<String, Type>,
    constants: Vec<(Str, Value)>,
    functions: Vec<(&'static str, Function)>,
}

impl Initializer {
    pub fn init_lexer(&self, lexer: &mut Lexer<impl Read>) {
        log::trace!("Initializing lexer with {} operators", self.operators.len());
        for op in &self.operators {
            lexer.add_operator(op.info.symbol.clone());
        }
    }

    pub fn init_parser(&self, parser: &mut Parser<impl Read>) {
        log::trace!(
            "Initializing parser with {} operators and {} types",
            self.operators.len(),
            self.types.len()
        );
        for op in &self.operators {
            if let Err(e) = parser.define_op(op.info.clone()) {
                panic!(
                    "Parser initialization failed when adding operator '{:?}': {:?}",
                    op, e
                );
            }
        }
    }

    pub fn init_type_checker(&self, type_checker: &mut TypeChecker) {
        log::trace!(
            "Initializing type checker with {} types, {} functions, and {} operators",
            self.types.len(),
            self.functions.len(),
            self.operators.len()
        );
        for (name, val) in &self.constants {
            type_checker.add_variable(name.to_string(), val.get_type().clone());
        }
        for op in &self.operators {
            type_checker.add_operator(op.clone());
        }
        for (name, ty) in &self.types {
            type_checker.add_type(name, ty.clone());
        }
        for (name, func) in &self.functions {
            // TODO: Implement support for function overloading (multiple variations)
            let native = match func {
                Function::Native(native) => Some(native.clone()),
                _ => None,
            };
            type_checker.add_registered_function(name, func.get_fn_type().clone(), native);
        }
    }

    pub fn init_environment(&self, env: &mut Environment) {
        log::trace!(
            "Initializing environment with {} values, {} functions, {} operators and {} types",
            self.constants.len(),
            self.functions.len(),
            self.operators.len(),
            self.types.len()
        );
        for (name, val) in &self.constants {
            if let Err(e) = env.add_value(name.clone(), val.clone(), &LineInfo::default()) {
                panic!(
                    "Environment initialization failed when adding value {}: {}",
                    name.to_string().yellow(),
                    e.message()
                );
            }
        }
        for (name, func) in &self.functions {
            env.register_native(name, func);
        }
        for op in &self.operators {
            match &op.handler {
                OpHandler::Runtime(RuntimeOpHandler {
                    function_name,
                    signature,
                }) => {
                    // TODO: Implement support for function overloading (multiple variations)
                    // Assert that the function is already in the environment
                    if let Some(func) = env.lookup_function(function_name) {
                        if !signature.function_type().equals(func.get_fn_type()).success {
                            panic!(
                                "Function type mismatch for operator {}: expected {}, but got {}",
                                op.info.symbol.clone().yellow(),
                                signature.function_type().pretty_print(),
                                func.get_type().pretty_print()
                            );
                        }
                    }
                }
                // Skip static operators
                OpHandler::Static(_) => {}
            }
        }
        for (name, ty) in &self.types {
            if let Err(e) = env.add_type(Str::String(name.to_string()), ty.clone()) {
                panic!(
                    "Environment initialization failed when adding type {}: {}",
                    name.to_string().yellow(),
                    e.message()
                );
            }
        }
    }

    pub fn extend(&mut self, other: Initializer) {
        log::trace!(
            "Extending initializer with additional {} operators, {} types, {} constants, and {} functions",
            other.operators.len(),
            other.types.len(),
            other.constants.len(),
            other.functions.len()
        );
        self.operators.extend(other.operators);
        self.types.extend(other.types);
        self.constants.extend(other.constants);
        self.functions.extend(other.functions);
    }
}

//--------------------------------------------------------------------------------------//
//                                   Standard Library                                   //
//--------------------------------------------------------------------------------------//

pub fn stdlib() -> Initializer {
    Initializer {
        operators: vec![
            Operator::new_runtime(
                "add".into(),
                "+".into(),
                OpPos::Infix,
                prec::ADDITIVE_PREC,
                OpAssoc::Left,
                false,
                OpSignature::from_function(arithmetic::add().get_fn_type()),
            ),
            Operator::new_runtime(
                "sub".into(),
                "-".into(),
                OpPos::Infix,
                prec::ADDITIVE_PREC,
                OpAssoc::Left,
                false,
                OpSignature::from_function(arithmetic::sub().get_fn_type()),
            ),
            Operator::new_runtime(
                "mul".into(),
                "*".into(),
                OpPos::Infix,
                prec::MULTIPLICATIVE_PREC,
                OpAssoc::Left,
                false,
                OpSignature::from_function(arithmetic::mul().get_fn_type()),
            ),
            Operator::new_runtime(
                "div".into(),
                "/".into(),
                OpPos::Infix,
                prec::MULTIPLICATIVE_PREC,
                OpAssoc::Left,
                false,
                OpSignature::from_function(arithmetic::div().get_fn_type()),
            ),
            Operator::new_runtime(
                "eq".into(),
                "==".into(),
                OpPos::Infix,
                prec::EQUALITY_PREC,
                OpAssoc::Left,
                false,
                OpSignature::from_function(logical::eq().get_fn_type()),
            ),
        ],
        types: vec![
            std_types::TYPE,
            std_types::UNIT,
            std_types::STRING,
            std_types::CHAR,
            std_types::BOOL,
            std_types::UINT1,
            std_types::UINT8,
            std_types::UINT16,
            std_types::UINT32,
            std_types::UINT64,
            std_types::UINT128,
            std_types::UINTBIG,
            std_types::INT8,
            std_types::INT16,
            std_types::INT32,
            std_types::INT64,
            std_types::INT128,
            std_types::INTBIG,
            std_types::FLOAT32,
            std_types::FLOAT64,
            std_types::FLOATBIG,
        ]
        .into_iter()
        .map(|ty| {
            if let Type::Literal(ref name) = ty {
                (name.to_string(), ty)
            } else {
                panic!("Expected literal type");
            }
        })
        .chain([
            ("uint".into(), std_types::UINT()),
            ("int".into(), std_types::INT()),
            ("float".into(), std_types::FLOAT()),
            ("num".into(), std_types::NUM()),
            ("List".into(), std_types::LIST()),
            ("Map".into(), std_types::MAP()),
        ])
        .collect(),
        constants: vec![
            (
                Str::String("pi".to_string()),
                Value::Number(Number::FloatingPoint(FloatingPoint::Float64(
                    std::f64::consts::PI,
                ))),
            ),
            (
                Str::String("tau".to_string()),
                Value::Number(Number::FloatingPoint(FloatingPoint::Float64(
                    std::f64::consts::TAU,
                ))),
            ),
            (
                Str::String("e".to_string()),
                Value::Number(Number::FloatingPoint(FloatingPoint::Float64(
                    std::f64::consts::E,
                ))),
            ),
            (
                Str::String("phi".to_string()),
                Value::Number(Number::FloatingPoint(FloatingPoint::Float64(
                    1.618_033_988_749_895,
                ))),
            ),
            (
                Str::String("sqrt2".to_string()),
                Value::Number(Number::FloatingPoint(FloatingPoint::Float64(
                    std::f64::consts::SQRT_2,
                ))),
            ),
            (
                Str::String("ln2".to_string()),
                Value::Number(Number::FloatingPoint(FloatingPoint::Float64(
                    std::f64::consts::LN_2,
                ))),
            ),
            (
                Str::String("ln10".to_string()),
                Value::Number(Number::FloatingPoint(FloatingPoint::Float64(
                    std::f64::consts::LN_10,
                ))),
            ),
            (
                Str::String("inf".to_string()),
                Value::Number(Number::FloatingPoint(FloatingPoint::Float64(f64::INFINITY))),
            ),
            (
                Str::String("NaN".to_string()),
                Value::Number(Number::FloatingPoint(FloatingPoint::Float64(f64::NAN))),
            ),
        ],
        functions: vec![
            ("add", arithmetic::add()),
            ("sub", arithmetic::sub()),
            ("mul", arithmetic::mul()),
            ("div", arithmetic::div()),
            ("eq", logical::eq()),
            ("print", system::print()),
            ("dbg", system::dbg()),
            ("typeof", system::type_of()),
            ("exit", system::exit()),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        interpreter::{env::global_env, eval::eval_expr},
        parser::parser::from_str,
        type_checker::checked_ast::{CheckedAst, CheckedParam},
    };

    #[test]
    fn unary_native_variants_use_the_checked_target() {
        for reverse in [false, true] {
            let mut init = stdlib();
            let mut variants = [
                Function::new_native(
                    "mark".into(),
                    |_, _| Ok(Value::Boolean(true)),
                    vec![CheckedParam::from_str("x", std_types::INT())],
                    std_types::BOOL,
                ),
                Function::new_native(
                    "mark".into(),
                    |_, _| Ok(Value::Boolean(false)),
                    vec![CheckedParam::from_str("x", std_types::STRING)],
                    std_types::BOOL,
                ),
            ];
            if reverse {
                variants.reverse();
            }
            for variant in variants {
                init.functions.push(("mark", variant));
            }
            let mut checker = TypeChecker::default();
            init.init_type_checker(&mut checker);
            let mut env = global_env();
            init.init_environment(&mut env);
            for (source, marker) in [("mark(1i32)", true), ("mark(\"text\")", false)] {
                let mut parser = from_str(source);
                init.init_parser(&mut parser);
                let call = checker.check_expr(&parser.parse_one().unwrap()).unwrap();
                assert!(matches!(
                    &call,
                    CheckedAst::FunctionCall { expr, .. } if matches!(expr.as_ref(), CheckedAst::Literal { value: Value::Function(f), .. } if matches!(f.as_ref(), Function::Native(_)))

                ));
                let mut without_target = global_env();
                without_target
                    .add_value(
                        "mark".into(),
                        Value::Function(Box::new(system::dbg())),
                        &LineInfo::default(),
                    )
                    .unwrap();
                assert_eq!(
                    eval_expr(&call, &mut without_target).unwrap(),
                    Value::Boolean(marker)
                );
                assert_eq!(eval_expr(&call, &mut env).unwrap(), Value::Boolean(marker));
            }
        }
    }
    #[test]
    fn lexical_callable_value_shadows_registered_native() {
        let init = stdlib();
        let mut checker = TypeChecker::default();
        init.init_type_checker(&mut checker);
        let mut env = global_env();
        init.init_environment(&mut env);
        let mut parser = from_str("{ let typeof = dbg; typeof(42) }");
        init.init_parser(&mut parser);
        let block = checker.check_expr(&parser.parse_one().unwrap()).unwrap();
        let CheckedAst::Block { exprs, .. } = &block else {
            panic!("expected block")
        };
        assert!(matches!(
            exprs.last(),
            Some(CheckedAst::FunctionCall { expr, .. }) if matches!(expr.as_ref(), CheckedAst::Identifier { .. })
        ));
        assert_eq!(eval_expr(&block, &mut env).unwrap().pretty_print(), "42");
    }
    #[test]
    fn later_argument_selects_the_native_variant() {
        for reverse in [false, true] {
            let mut init = stdlib();
            let make = |second, handler| {
                Function::new_native(
                    "pick".into(),
                    handler,
                    vec![
                        CheckedParam::from_str("first", std_types::INT()),
                        CheckedParam::from_str("second", second),
                    ],
                    std_types::BOOL,
                )
            };
            let mut variants = [
                make(std_types::INT(), |_, _| Ok(Value::Boolean(true))),
                make(std_types::STRING, |_, _| Ok(Value::Boolean(false))),
            ];
            if reverse {
                variants.reverse();
            }
            init.functions
                .extend(variants.map(|variant| ("pick", variant)));
            let mut checker = TypeChecker::default();
            init.init_type_checker(&mut checker);
            let mut env = global_env();
            init.init_environment(&mut env);
            let mut check = |source: &str| {
                let mut parser = from_str(source);
                init.init_parser(&mut parser);
                checker.check_expr(&parser.parse_one().unwrap())
            };
            for (source, expected) in [("pick(1i32, 2i32)", true), ("pick(1i32)(\"s\")", false)] {
                assert_eq!(
                    eval_expr(&check(source).unwrap(), &mut env).unwrap(),
                    Value::Boolean(expected)
                );
            }
            assert!(format!("{:?}", check("pick(1i32)").unwrap_err()).contains("Ambiguous call"));
            assert!(format!("{:?}", check("pick(1i32, true)").unwrap_err()).contains("No variant"));
        }
    }

    #[test]
    fn returned_native_is_callable() {
        let init = stdlib();
        let mut checker = TypeChecker::default();
        init.init_type_checker(&mut checker);
        let mut env = global_env();
        init.init_environment(&mut env);
        let mut parser = from_str("dbg(typeof)(42)");
        init.init_parser(&mut parser);
        let call = checker.check_expr(&parser.parse_one().unwrap()).unwrap();
        assert_eq!(
            eval_expr(&call, &mut env).unwrap(),
            Value::Type(std_types::UINT8)
        );
    }
}
