//! `finish!`: writes the contracts of the crate during its build.

use std::env;
use std::path::PathBuf;

use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitStr, Token};
use upwell_contract::{CONTRACT_ENV, MARKER_SUPPORT, WrittenContracts};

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

        let folder: LitStr = input.parse()?;

        finish.contract = Some(parse_folder(&folder)?);
        input.parse::<Option<Token![,]>>()?;

        Ok(finish)
    }
}

fn parse_folder(folder: &LitStr) -> syn::Result<PathBuf> {
    let path = PathBuf::from(folder.value());

    if path.as_os_str().is_empty() || path.has_root() {
        return Err(syn::Error::new_spanned(
            folder,
            "expected a folder relative to the package, such as \"../client/contract\"",
        ));
    }

    Ok(path)
}

/// Writes the contracts and makes the build depend on the files, so that Cargo restores one that is
/// deleted.
///
/// Writing them compiles the crate again. That run gets the module that marker functions use.
pub(crate) fn expand(finish: &Finish) -> TokenStream {
    if env::var_os(CONTRACT_ENV).is_some() {
        let support: TokenStream = MARKER_SUPPORT.parse().expect("the module is valid Rust");

        return support;
    }

    let contracts = match upwell_contract::write_contracts(finish.contract.as_deref()) {
        Ok(contracts) => contracts,
        Err(error) => {
            eprintln!("warning: the contracts of this crate were not updated: {error}");

            return TokenStream::new();
        }
    };

    for problem in &contracts.problems {
        eprintln!("warning: {problem}");
    }

    include(&contracts)
}

/// Makes the crate depend on the files.
fn include(contracts: &WrittenContracts) -> TokenStream {
    let mut files = Vec::new();

    for file in &contracts.files {
        match file.to_str() {
            Some(file) => files.push(file),
            None => eprintln!(
                "warning: a change to `{}` does not build the crate again, because the path is not \
                 valid Unicode",
                file.display()
            ),
        }
    }

    quote! {
        const _: &[&[u8]] = &[#(::core::include_bytes!(#files)),*];
    }
}

#[cfg(test)]
mod tests;
