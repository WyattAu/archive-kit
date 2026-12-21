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

    // ---- borrowed view ----
    // Supported accessor types map to zero-copy / cheap-copy accessors;
    // everything else is validated through its `Field` impl but exposed
    // only via `payload()`.
    let view_name = syn::Ident::new(&format!("{name}View"), name.span());
    let mut ctor: Vec<syn::Ident> = Vec::new();
    let mut walk = Vec::new();
    let mut accessors = Vec::new();
    let mut view_fields = Vec::new();
    let mut validate = Vec::new();
    for (field, ty) in field_names.iter().zip(&field_types) {
        let offset_ident = syn::Ident::new(&format!("{field}_at"), field.span());
        let kind = field_kind(ty);
        if !matches!(kind, FieldKind::Opaque) {
            ctor.push(offset_ident.clone());
        }
        match kind {
            FieldKind::Scalar(skip, getter) => {
                let skip = syn::Ident::new(skip, field.span());
                let getter = syn::Ident::new(getter, field.span());
                walk.push(quote! {
                    let #offset_ident = cursor.pos();
                    let _ = cursor.#skip()?;
                });
                accessors.push(quote! {
                    /// View accessor for this field.
                    pub fn #field(&self) -> #ty {
                        ::archive_kit::view_support::#getter(self.payload, self.#offset_ident)
                    }
                });
                view_fields.push(quote! { #offset_ident: usize });
            }
            FieldKind::Str => {
                walk.push(quote! {
                    let #offset_ident = cursor.pos();
                    let bytes = cursor.get_bytes()?;
                    ::core::str::from_utf8(bytes)
                        .map_err(|_| ::archive_kit::ArchiveError::InvalidUtf8)?;
                });
                accessors.push(quote! {
                    /// Borrowed view accessor for this field.
                    pub fn #field(&self) -> &'a str {
                        ::archive_kit::view_support::str_at(self.payload, self.#offset_ident)
                    }
                });
                view_fields.push(quote! { #offset_ident: usize });
            }
            FieldKind::Bytes => {
                walk.push(quote! {
                    let #offset_ident = cursor.pos();
                    let _ = cursor.get_bytes()?;
                });
                accessors.push(quote! {
                    /// Borrowed view accessor for this field.
                    pub fn #field(&self) -> &'a [u8] {
                        ::archive_kit::view_support::bytes_at(self.payload, self.#offset_ident)
                    }
                });
                view_fields.push(quote! { #offset_ident: usize });
            }
            FieldKind::Opaque => {
                validate.push(quote! {
                    let _ = <#ty as ::archive_kit::Field>::read_field(&mut cursor)?;
                });
            }
        }
    }

    Ok(quote! {
        /// Borrowed view over the payload (see `ArchiveView`).
        #[derive(Debug)]
        pub struct #view_name<'a> {
            payload: &'a [u8],
            #(#view_fields,)*
        }

        impl<'a> #view_name<'a> {
            /// The raw payload bytes.
            #[must_use]
            pub fn payload(&self) -> &'a [u8] {
                self.payload
            }

            #(#accessors)*
        }

        impl #impl_generics ::archive_kit::ArchiveView for #name #ty_generics #where_clause {
            type View<'a> = #view_name<'a> where Self: 'a;

            fn view(payload: &[u8]) -> ::core::result::Result<Self::View<'_>, ::archive_kit::ArchiveError> {
                let mut cursor = ::archive_kit::ArchiveReader::payload_only(payload);
                #(#walk)*
                #(#validate)*
                ::core::result::Result::Ok(#view_name {
                    payload,
                    #(#ctor,)*
                })
            }
        }

        impl #impl_generics ::archive_kit::Field for #name #ty_generics #where_clause {
            fn write_field(
                &self,
                w: &mut dyn ::archive_kit::ArchiveWrite,
            ) -> ::core::result::Result<(), ::archive_kit::writer::WriteError> {
                <Self as ::archive_kit::Layout>::write(self, w)
            }

            fn read_field(
                r: &mut ::archive_kit::ArchiveReader<'_>,
            ) -> ::core::result::Result<Self, ::archive_kit::ArchiveError> {
                <Self as ::archive_kit::Layout>::read(r)
            }
        }

        impl #impl_generics ::archive_kit::Layout for #name #ty_generics #where_clause {
            const SCHEMA: &'static str = #schema_expr;
            const KIND: &'static str = #kind_expr;

            fn write(
                &self,
                w: &mut dyn ::archive_kit::ArchiveWrite,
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

enum FieldKind {
    Scalar(&'static str, &'static str),
    Str,
    Bytes,
    Opaque,
}

fn field_kind(ty: &syn::Type) -> FieldKind {
    let syn::Type::Path(path) = ty else {
        return FieldKind::Opaque;
    };
    let Some(segment) = path.path.segments.last() else {
        return FieldKind::Opaque;
    };
    match segment.ident.to_string().as_str() {
        "u8" => FieldKind::Scalar("get_u8", "u8_at"),
        "u16" => FieldKind::Scalar("get_u16_le", "u16_at"),
        "u32" => FieldKind::Scalar("get_u32_le", "u32_at"),
        "u64" => FieldKind::Scalar("get_u64_le", "u64_at"),
        "i64" => FieldKind::Scalar("get_i64_le", "i64_at"),
        "bool" => FieldKind::Scalar("get_u8", "bool_at"),
        "String" => FieldKind::Str,
        "Vec" => FieldKind::Bytes,
        _ => FieldKind::Opaque,
    }
}
