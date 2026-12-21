//! Derive macro for archive-kit layouts.
//!
//! ```ignore
//! #[derive(archive_kit::Archive)]
//! #[archive(schema = "estate.trade.v1", kind = "trade")]
//! struct Trade { seq: u64, symbol: String }
//! ```
//!
//! Without attributes the schema is `module_path::Type.v1` and the kind
//! is the type name: both are wire commitments, so changing fields means
//! changing the schema.

use proc_macro::TokenStream;
use quote::quote;
use syn::{
    parse_macro_input, punctuated::Punctuated, Data, DeriveInput, Fields, LitStr, MetaNameValue,
    Token,
};

#[proc_macro_derive(Archive, attributes(archive))]
pub fn derive_archive(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand(input) {
        Ok(ts) => ts.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

fn expand(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "Archive derives only on structs in v0.1",
        ));
    };
    let Fields::Named(named) = &data.fields else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "Archive requires named fields",
        ));
    };

    let (schema, kind) = attributes(&input)?;
    let schema_expr = match schema {
        Some(lit) => quote! { #lit },
        None => quote! {
            ::core::concat!(::core::module_path!(), "::", ::core::stringify!(#name), ".v1")
        },
    };
    let kind_expr = match kind {
        Some(lit) => quote! { #lit },
        None => quote! { ::core::stringify!(#name) },
    };

    let field_names: Vec<_> = named
        .named
        .iter()
        .map(|f| f.ident.as_ref().expect("named field"))
        .collect();
    let field_types: Vec<_> = named.named.iter().map(|f| &f.ty).collect();

    Ok(quote! {
        impl #impl_generics ::archive_kit::Layout for #name #ty_generics #where_clause {
            const SCHEMA: &'static str = #schema_expr;
            const KIND: &'static str = #kind_expr;

            fn write(
                &self,
                w: &mut ::archive_kit::ArchiveWriter<'_>,
            ) -> ::core::result::Result<(), ::archive_kit::writer::WriteError> {
                #(
                    ::archive_kit::Field::write_field(&self.#field_names, w)?;
                )*
                ::core::result::Result::Ok(())
            }

            fn read(
                r: &mut ::archive_kit::ArchiveReader<'_>,
            ) -> ::core::result::Result<Self, ::archive_kit::ArchiveError> {
                ::core::result::Result::Ok(Self {
                    #(
                        #field_names: <#field_types as ::archive_kit::Field>::read_field(r)?,
                    )*
                })
            }
        }
    })
}

fn attributes(input: &DeriveInput) -> syn::Result<(Option<LitStr>, Option<LitStr>)> {
    let mut schema = None;
    let mut kind = None;
    for attr in &input.attrs {
        if !attr.path().is_ident("archive") {
            continue;
        }
        let pairs =
            attr.parse_args_with(Punctuated::<MetaNameValue, Token![,]>::parse_terminated)?;
        for pair in pairs {
            if pair.path.is_ident("schema") {
                schema = Some(as_string(&pair.value)?);
            } else if pair.path.is_ident("kind") {
                kind = Some(as_string(&pair.value)?);
            } else {
                return Err(syn::Error::new_spanned(
                    pair.path,
                    "unknown archive attribute (expected schema or kind)",
                ));
            }
        }
    }
    Ok((schema, kind))
}

fn as_string(expr: &syn::Expr) -> syn::Result<LitStr> {
    match expr {
        syn::Expr::Lit(lit) => match &lit.lit {
            syn::Lit::Str(s) => Ok(s.clone()),
            other => Err(syn::Error::new_spanned(other, "expected a string literal")),
        },
        other => Err(syn::Error::new_spanned(other, "expected a string literal")),
    }
}
