use quote::ToTokens as _;

use super::*;
use crate::methods::spec_impl::classify::classify;
use crate::methods::spec_impl::expand::tests::Rpcs;

/// Checks that splitting `item` gives `expected`.
fn assert_split(item: ItemImpl, expected: &TokenStream) {
    let paths = Paths::upwell();
    let methods = classify(&mut Rpcs, &item, &paths).methods;
    let target = SplitTarget {
        spec: &parse_quote!(specs::LedgerApi),
        call_context: &parse_quote!(RpcCall),
        paths: &paths,
    };

    let split = split(item, methods, &target);

    assert_eq!(split.to_string(), expected.to_string());
}

#[test]
fn a_block_without_context_parameters_is_unchanged() {
    let item: ItemImpl = parse_quote! {
        #[cfg(unix)]
        impl specs::LedgerApi for Ledger {
            #[allow(unused)]
            async fn record(&self, mut amount: u32, (left, _): (u32, u32)) -> u32 { amount }
        }
    };

    assert_split(item.clone(), &item.into_token_stream());
}

#[test]
fn a_method_with_context_parameters_becomes_three() {
    let item = parse_quote! {
        impl specs::LedgerApi for Ledger {
            async fn record(
                &self,
                mut amount: u32,
                (left, _): (u32, u32),
                #[context] Extract(audit): Extract<Audit>,
                #[context] cx: Peer,
            ) -> u32 {
                amount
            }

            async fn check(&self) -> bool { true }
        }
    };
    let expected = quote! {
        const _: () = {
            #[allow(unused_imports)]
            use specs::LedgerApi as _;

            #[allow(clippy::too_many_arguments, clippy::type_complexity)]
            trait __UpwellBodies: specs::LedgerApi {
                async fn __upwell_impl_record(
                    &self,
                    __upwell_arg0: u32,
                    __upwell_arg1: (u32, u32),
                    __upwell_context0: Extract<Audit>,
                    __upwell_context1: Peer
                ) -> u32;
            }

            #[allow(clippy::unknown_clippy_lints, clippy::unused_async_trait_impl)]
            impl __UpwellBodies for Ledger {
                async fn __upwell_impl_record(
                    &self,
                    mut amount: u32,
                    (left, _): (u32, u32),
                    Extract(audit): Extract<Audit>,
                    cx: Peer
                ) -> u32 {
                    amount
                }
            }

            impl specs::LedgerApi for Ledger {
                async fn record(&self, __upwell_arg0: u32, __upwell_arg1: (u32, u32)) -> u32 {
                    let __upwell_context0 = match current::<Extract<Audit> >().await {
                        ::core::result::Result::Ok(value) => value,
                        ::core::result::Result::Err(error) => {
                            ::upwell::context::direct_call_failed(
                                "LedgerApi::record",
                                &["audit", "cx"],
                                &error
                            )
                        }
                    };
                    let __upwell_context1 = match current::<Peer>().await {
                        ::core::result::Result::Ok(value) => value,
                        ::core::result::Result::Err(error) => {
                            ::upwell::context::direct_call_failed(
                                "LedgerApi::record",
                                &["audit", "cx"],
                                &error
                            )
                        }
                    };

                    <Self as __UpwellBodies>::__upwell_impl_record(
                        self, __upwell_arg0, __upwell_arg1, __upwell_context0, __upwell_context1
                    ).await
                }

                async fn check(&self) -> bool { true }

                #[doc(hidden)]
                async fn __upwell_call_record(
                    &self,
                    cx: &mut RpcCall,
                    __upwell_arg0: u32,
                    __upwell_arg1: (u32, u32)
                ) -> u32 {
                    let __upwell_context0 = cx.get::<Extract<Audit> >().await;
                    let __upwell_context1 = cx.get::<Peer>().await;

                    <Self as __UpwellBodies>::__upwell_impl_record(
                        self, __upwell_arg0, __upwell_arg1, __upwell_context0, __upwell_context1
                    ).await
                }
            }

            const _: () = { assert_provided!(Extract<Audit>); };
            const _: () = { assert_provided!(Peer); };
        };
    };

    assert_split(item, &expected);
}

#[test]
fn every_piece_repeats_the_conditions_and_lint_levels() {
    let item = parse_quote! {
        /// Moves entries.
        #[cfg(unix)]
        #[expect(unused_mut)]
        impl specs::LedgerApi for Ledger {
            /// Moves an entry.
            #[cfg(test)]
            #[allow(deprecated)]
            #[expect(unused)]
            #[instrument]
            async fn r#move(&self, #[context] _: Peer) {}
        }
    };
    let expected = quote! {
        #[cfg(unix)]
        #[expect(unused_mut)]
        const _: () = {
            #[allow(unused_imports)]
            use specs::LedgerApi as _;

            #[allow(clippy::too_many_arguments, clippy::type_complexity)]
            trait __UpwellBodies: specs::LedgerApi {
                #[cfg(test)]
                #[allow(deprecated)]
                async fn __upwell_impl_move(&self, __upwell_context0: Peer);
            }

            #[allow(clippy::unknown_clippy_lints, clippy::unused_async_trait_impl)]
            impl __UpwellBodies for Ledger {
                #[cfg(test)]
                #[allow(deprecated)]
                #[expect(unused)]
                #[instrument]
                async fn __upwell_impl_move(&self, _: Peer) {}
            }

            /// Moves entries.
            impl specs::LedgerApi for Ledger {
                /// Moves an entry.
                #[cfg(test)]
                #[allow(deprecated)]
                async fn r#move(&self) {
                    let __upwell_context0 = match current::<Peer>().await {
                        ::core::result::Result::Ok(value) => value,
                        ::core::result::Result::Err(error) => {
                            ::upwell::context::direct_call_failed("LedgerApi::move", &["_"], &error)
                        }
                    };

                    <Self as __UpwellBodies>::__upwell_impl_move(self, __upwell_context0).await
                }

                #[cfg(test)]
                #[allow(deprecated)]
                #[doc(hidden)]
                async fn __upwell_call_move(&self, cx: &mut RpcCall) {
                    let __upwell_context0 = cx.get::<Peer>().await;

                    <Self as __UpwellBodies>::__upwell_impl_move(self, __upwell_context0).await
                }
            }

            #[cfg(test)]
            const _: () = { assert_provided!(Peer); };
        };
    };

    assert_split(item, &expected);
}
