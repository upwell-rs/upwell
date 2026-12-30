//! `finish!`: writes the contracts of the crate during its build.

use std::env;
use std::path::PathBuf;

use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitStr, Token};
use upwell_contract::{CONTRACT_ENV, MARKER_SUPPORT, write_contracts};

use crate::{NoExt, unknown_key_error};

/// The input of `finish!`.
#[derive(Debug, Default)]
pub(crate) struct Finish {
    /// Another folder for the contracts, relative to the package.
    contract: Option<PathBuf>,
}

impl Parse for Finish {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut finish = Self::default();

        if input.is_empty() {
            return Ok(finish);
        }

        let key: Ident = input.parse()?;

        if key != "contract" {
            return Err(unknown_key_error::<NoExt>(&key, &["contract"]));
        }

        input.parse::<Token![=]>()?;
        finish.contract = Some(PathBuf::from(input.parse::<LitStr>()?.value()));
        input.parse::<Option<Token![,]>>()?;

        Ok(finish)
    }
}

/// Writes the contracts and makes the build depend on the files, so that Cargo restores one that is
/// deleted.
///
/// Writing them compiles the crate again. That run gets the module that marker functions use.
pub(crate) fn expand(finish: &Finish) -> TokenStream {
    if env::var_os(CONTRACT_ENV).is_some() {
        return MARKER_SUPPORT.parse().expect("the module is valid Rust");
    }

    let contracts = match write_contracts(finish.contract.as_deref()) {
        Ok(contracts) => contracts,
        Err(error) => {
            eprintln!("warning: the contracts of this crate were not updated: {error}");

            return TokenStream::new();
        }
    };
    let files = contracts.files.iter().filter_map(|file| file.to_str());

    for problem in &contracts.problems {
        eprintln!("warning: {problem}");
    }

    quote! {
        const _: &[&[u8]] = &[#(::core::include_bytes!(#files)),*];
    }
}

#[cfg(test)]
mod tests;
