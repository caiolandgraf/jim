use heck::{ToKebabCase, ToLowerCamelCase, ToSnakeCase, ToUpperCamelCase};
use pluralizer::pluralize;
use serde_json::Value;
use std::collections::HashMap;
use tera::{Context, Filter, Function, Result as TeraResult, Tera, Value as TeraValue};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TemplateError {
    #[error("template error: {0}")]
    Tera(#[from] tera::Error),
}

pub struct TemplateEngine {
    tera: Tera,
}

impl TemplateEngine {
    pub fn new() -> Result<Self, TemplateError> {
        let mut tera = Tera::default();
        register_case_helpers(&mut tera);
        Ok(Self { tera })
    }

    pub fn render_str(
        &mut self,
        name: &str,
        template: &str,
        vars: &HashMap<String, Value>,
    ) -> Result<String, TemplateError> {
        self.tera.add_raw_template(name, template)?;
        let mut context = Context::new();
        for (key, value) in vars {
            context.insert(key, value);
        }
        Ok(self.tera.render(name, &context)?)
    }
}

impl Default for TemplateEngine {
    fn default() -> Self {
        Self::new().expect("template engine")
    }
}

fn register_case_helpers(tera: &mut Tera) {
    tera.register_function("snake", case_fn(CaseKind::Snake));
    tera.register_function("camel", case_fn(CaseKind::Camel));
    tera.register_function("pascal", case_fn(CaseKind::Pascal));
    tera.register_function("kebab", case_fn(CaseKind::Kebab));
    tera.register_function("plural", case_fn(CaseKind::Plural));
    tera.register_function("singular", case_fn(CaseKind::Singular));
    tera.register_function("upper", case_fn(CaseKind::Upper));
    tera.register_function("lower", case_fn(CaseKind::Lower));

    tera.register_filter("snake", case_filter(CaseKind::Snake));
    tera.register_filter("camel", case_filter(CaseKind::Camel));
    tera.register_filter("pascal", case_filter(CaseKind::Pascal));
    tera.register_filter("kebab", case_filter(CaseKind::Kebab));
    tera.register_filter("plural", case_filter(CaseKind::Plural));
    tera.register_filter("singular", case_filter(CaseKind::Singular));
    tera.register_filter("upper", case_filter(CaseKind::Upper));
    tera.register_filter("lower", case_filter(CaseKind::Lower));
}

#[derive(Clone, Copy)]
enum CaseKind {
    Snake,
    Camel,
    Pascal,
    Kebab,
    Plural,
    Singular,
    Upper,
    Lower,
}

fn transform(kind: CaseKind, input: &str) -> String {
    match kind {
        CaseKind::Snake => input.to_snake_case(),
        CaseKind::Camel => input.to_lower_camel_case(),
        CaseKind::Pascal => input.to_upper_camel_case(),
        CaseKind::Kebab => input.to_kebab_case(),
        CaseKind::Plural => pluralize(input, 2, false),
        CaseKind::Singular => pluralize(input, 1, false),
        CaseKind::Upper => input.to_uppercase(),
        CaseKind::Lower => input.to_lowercase(),
    }
}

fn case_fn(kind: CaseKind) -> impl Function {
    move |args: &HashMap<String, TeraValue>| -> TeraResult<TeraValue> {
        let input = args
            .get("name")
            .or_else(|| args.get("value"))
            .or_else(|| args.values().next())
            .and_then(|v| v.as_str())
            .ok_or_else(|| tera::Error::msg("expected a string argument"))?;
        Ok(TeraValue::String(transform(kind, input)))
    }
}

fn case_filter(kind: CaseKind) -> impl Filter {
    move |value: &TeraValue, _args: &HashMap<String, TeraValue>| -> TeraResult<TeraValue> {
        let input = value
            .as_str()
            .ok_or_else(|| tera::Error::msg("filter expects a string"))?;
        Ok(TeraValue::String(transform(kind, input)))
    }
}

pub fn snake(name: &str) -> String {
    name.to_snake_case()
}

pub fn camel(name: &str) -> String {
    name.to_lower_camel_case()
}

pub fn pascal(name: &str) -> String {
    name.to_upper_camel_case()
}

pub fn kebab(name: &str) -> String {
    name.to_kebab_case()
}

pub fn plural(name: &str) -> String {
    pluralize(name, 2, false)
}

pub fn singular(name: &str) -> String {
    pluralize(name, 1, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake_and_pascal_filters() {
        let mut engine = TemplateEngine::new().unwrap();
        let mut vars = HashMap::new();
        vars.insert("Name".into(), serde_json::json!("UserProfile"));
        let out = engine
            .render_str("t", "{{ Name | snake }} {{ Name | pascal }}", &vars)
            .unwrap();
        assert_eq!(out, "user_profile UserProfile");
    }

    #[test]
    fn plural_helper() {
        assert_eq!(plural("User"), "Users");
        assert_eq!(singular("Users"), "User");
    }
}
