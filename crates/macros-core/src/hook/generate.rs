//! Code generation for a parsed `#[hook]` method.

use proc_macro2::TokenStream;
use quote::{format_ident, quote, quote_spanned};
use syn::{LitStr, Type};

use super::parse::HookInfo;
use crate::inject::registrations::{RegisteringMethod, RegistrationKind, register_catalogued};
use crate::paths::Paths;

/// Emits a hook's deps reporter, erased call, and `HookDescriptor` (appended to the type's
/// `{Type}Hooks` slice) and catalogued under `self_ty` by the name `name`. `index` disambiguates
/// multiple hooks on one type.
///
/// The receiver is resolved only for a method that takes `&self`, through the component source
/// resolver of the erased resolver context, so the hook layer never names the container; a
/// self-less hook is an associated call. A `Result` return is unwrapped, its error boxed into the
/// hook error (the hook layer sits below the daemon, so it cannot name the daemon error), and the
/// value is bound at the kind's `Output` for a participant or at `()` for an observer, so a
/// mismatched return is a compile error and an observer can never return an action. The ordinal is
/// `line!()` at the method's span, so a type's hooks run in source order on the `inventory`
/// backend, which does not preserve registration order, as they do on `linkme`.
pub fn generate_hook(
    self_ty: &Type,
    name: &LitStr,
    registrations_slice: &syn::Ident,
    info: &HookInfo,
    index: usize,
    paths: &Paths,
) -> TokenStream {
    let any = quote!(::core::any);
    let hook_kind = paths.core("HookKind");
    let hook_param = paths.core("HookParam");
    let hook_descriptor = paths.core("HookDescriptor");
    let resolver_ctx = paths.core("ResolverCtx");
    let resolver_ctx_ext = paths.core("ResolverCtxExt");
    let component_source = paths.core("ComponentSource");
    let component = paths.core("Component");
    let dependency_descriptor = paths.core("DependencyDescriptor");
    let type_descriptor = paths.core("TypeDescriptor");
    let hook_error = paths.core("HookError");
    let hook_result = paths.core("HookResult");

    let hook_role = paths.core("HookRole");
    let hook_routing = paths.core("HookRouting");

    let kind = &info.attr.kind;
    let method = &info.ident;

    let deps_fn = format_ident!("__upwell_hook_{index}_deps");
    let call_fn = format_ident!("__upwell_hook_{index}_call");
    let kind_ty_fn = format_ident!("__upwell_hook_{index}_kind_ty");
    let descriptor_static = format_ident!("__UPWELL_HOOK_{index}");

    let arg_idents: Vec<_> = (0..info.params.len())
        .map(|i| format_ident!("__a{i}"))
        .collect();
    let param_tys: Vec<&Type> = info.params.iter().map(|p| &p.ty).collect();
    let param_paths: Vec<TokenStream> = info
        .params
        .iter()
        .map(|p| match &p.path {
            Some(lit) => quote!(::core::option::Option::Some(#lit)),
            None => quote!(::core::option::Option::None),
        })
        .collect();

    let invoke = if info.takes_self {
        quote! {
            let __svc = #resolver_ctx_ext::get_resolver::<#component_source>(__ctx)
                .and_then(|__src| __src.component::<#self_ty>())
                .ok_or(#hook_error::MissingReceiver(<#self_ty as #component>::NAME))?;
            let __out = __svc.#method(#(#arg_idents),*).await;
        }
    } else {
        quote! {
            let __out = <#self_ty>::#method(#(#arg_idents),*).await;
        }
    };

    let output = if info.attr.observe {
        quote!(())
    } else {
        quote!(<#kind as #hook_kind>::Output)
    };
    let normalize = if info.is_result {
        quote! {
            let __out: #output = __out.map_err(|__e| #hook_error::Other(__e.into()))?;
        }
    } else {
        quote! {
            let __out: #output = __out;
        }
    };
    let role = info
        .attr
        .observe
        .then(|| quote!(.with_role(#hook_role::Observer)));
    let routing = info
        .attr
        .always
        .then(|| quote!(.with_routing(#hook_routing::Always)));

    let ordinal = quote_spanned!(method.span()=> ::core::line!());
    let source = crate::source::item_source(
        method.span(),
        &crate::source::associated_item(self_ty, method),
        paths,
    );
    let hook_literal = quote! {
        #hook_descriptor::new(
            #ordinal,
            #type_descriptor::of::<#self_ty>(#name),
            <#kind as #hook_kind>::NAME,
            #kind_ty_fn,
            #deps_fn,
            #call_fn,
        )
        #role
        #routing
        .with_source(#source)
    };
    let subject_name = name.value();
    let register = register_catalogued(
        RegisteringMethod {
            self_ty,
            subject_name: &subject_name,
            ident: method,
        },
        registrations_slice,
        &descriptor_static,
        RegistrationKind::Hook,
        hook_literal,
        paths,
    );

    quote! {
        fn #deps_fn() -> ::std::vec::Vec<#dependency_descriptor> {
            ::std::vec![
                #( <#param_tys as #hook_param<#kind>>::dependency(#param_paths) ),*
            ]
        }

        fn #kind_ty_fn() -> #any::TypeId {
            #any::TypeId::of::<#kind>()
        }

        #[allow(unused_variables)]
        fn #call_fn<'a>(
            __ctx: &'a (dyn #resolver_ctx + ::core::marker::Send + ::core::marker::Sync),
            __cx: &'a (dyn #any::Any + ::core::marker::Send + ::core::marker::Sync),
        ) -> ::core::pin::Pin<
            ::std::boxed::Box<
                dyn ::core::future::Future<
                    Output = #hook_result<::std::boxed::Box<dyn #any::Any + ::core::marker::Send>>,
                > + ::core::marker::Send + 'a,
            >,
        > {
            ::std::boxed::Box::pin(async move {
                let __cx = __cx
                    .downcast_ref::<<#kind as #hook_kind>::Cx>()
                    .expect("hook context matches its kind");

                #(
                    let #arg_idents =
                        <#param_tys as #hook_param<#kind>>::extract(__cx, #param_paths)?;
                )*

                #invoke

                #normalize

                ::core::result::Result::Ok(
                    ::std::boxed::Box::new(__out) as ::std::boxed::Box<dyn #any::Any + ::core::marker::Send>
                )
            })
        }

        #register
    }
}
