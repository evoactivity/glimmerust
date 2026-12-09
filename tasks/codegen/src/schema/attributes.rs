//! Reads the `transfer` attributes on the AST types.
//!
//! They are written as `#[cfg_attr(any(), transfer(...))]`. The predicate
//! `any()` is always false, so the compiler drops the attribute and the
//! library needs no macro to accept it. Only this tool reads it.

use syn::{Attribute, LitStr, Meta, Token};

/// Every key that a `transfer` attribute can have. [super::StructDef] and
/// [super::FieldDef] say what each one does.
#[derive(Default)]
pub struct TransferAttributes {
    pub builder: Option<String>,
    pub pass_type: bool,
    pub js_value: Option<String>,
    pub no_visitor_keys: bool,
    pub skip: bool,
    pub visit: bool,
    pub no_visit: bool,
    pub rename: Option<String>,
    pub empty_if: Option<String>,
    pub default_if_none: Option<String>,
    pub assign_if_some: bool,
    pub type_name: Option<String>,
    pub js_fields: Option<String>,
    pub parent_links: bool,
    pub no_type: bool,
    pub js_hook: Option<String>,
    pub ts: bool,
    pub parent: bool,
}

impl TransferAttributes {
    pub fn has_struct_keys(&self) -> bool {
        self.builder.is_some()
            || self.pass_type
            || self.js_value.is_some()
            || self.no_visitor_keys
            || self.type_name.is_some()
            || self.js_fields.is_some()
            || self.parent_links
            || self.no_type
            || self.js_hook.is_some()
    }

    pub fn has_field_keys(&self) -> bool {
        self.skip
            || self.visit
            || self.no_visit
            || self.rename.is_some()
            || self.empty_if.is_some()
            || self.default_if_none.is_some()
            || self.assign_if_some
            || self.ts
            || self.parent
    }
}

pub fn read_transfer_attributes(attributes: &[Attribute]) -> syn::Result<TransferAttributes> {
    let mut result = TransferAttributes::default();
    for attribute in attributes {
        if !attribute.path().is_ident("cfg_attr") {
            continue;
        }
        let Some(inner) = get_transfer_list(attribute)? else {
            continue;
        };
        inner.parse_nested_meta(|meta| {
            let read_string =
                || -> syn::Result<String> { Ok(meta.value()?.parse::<LitStr>()?.value()) };
            let key = meta
                .path
                .get_ident()
                .map(|ident| ident.to_string())
                .unwrap_or_default();
            match key.as_str() {
                "builder" => result.builder = Some(read_string()?),
                "pass_type" => result.pass_type = true,
                "js_value" => result.js_value = Some(read_string()?),
                "no_visitor_keys" => result.no_visitor_keys = true,
                "skip" => result.skip = true,
                "visit" => result.visit = true,
                "no_visit" => result.no_visit = true,
                "rename" => result.rename = Some(read_string()?),
                "empty_if" => result.empty_if = Some(read_string()?),
                "default_if_none" => result.default_if_none = Some(read_string()?),
                "assign_if_some" => result.assign_if_some = true,
                "type_name" => result.type_name = Some(read_string()?),
                "js_fields" => result.js_fields = Some(read_string()?),
                "parent_links" => result.parent_links = true,
                "no_type" => result.no_type = true,
                "js_hook" => result.js_hook = Some(read_string()?),
                "ts" => result.ts = true,
                "parent" => result.parent = true,
                _ => return Err(meta.error("unknown transfer attribute key")),
            }
            Ok(())
        })?;
    }
    Ok(result)
}

/// The `transfer(...)` list of a `cfg_attr(any(), transfer(...))` attribute.
fn get_transfer_list(attribute: &Attribute) -> syn::Result<Option<syn::MetaList>> {
    attribute.parse_args_with(|input: syn::parse::ParseStream| {
        let predicate: Meta = input.parse()?;
        input.parse::<Token![,]>()?;
        let inner: Meta = input.parse()?;
        let is_never = matches!(&predicate, Meta::List(list)
            if list.path.is_ident("any") && list.tokens.is_empty());
        match inner {
            Meta::List(list) if list.path.is_ident("transfer") => {
                if !is_never {
                    return Err(input.error("a transfer attribute must use `cfg_attr(any(), ...)`"));
                }
                Ok(Some(list))
            }
            _ => Ok(None),
        }
    })
}
