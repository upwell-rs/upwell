//! The constructor and the setters of a [`ClientMethod`].

use proc_macro2::TokenStream;
use syn::{Ident, Type};

use super::method::{Capability, ClientMethod};

impl ClientMethod {
    /// Describes the client method `ident`, which calls `path` with the call shape `capability`
    /// and returns `response`, the type of a single response message. A protocol crate calls this
    /// and then the setters.
    ///
    /// Without them the method takes no request, has an opaque error body and uses the defaults
    /// of its capability.
    #[must_use]
    pub fn new(
        ident: Ident,
        path: impl Into<String>,
        capability: Capability,
        response: Type,
    ) -> Self {
        Self {
            ident,
            path: path.into(),
            capability,
            request: None,
            encode_as: None,
            req_item: None,
            resp_item: None,
            response,
            error_ty: None,
            extra_args: Vec::new(),
            request_envelope: None,
            request_builder: None,
            response_envelope: None,
            response_mapper: None,
            override_bounds: None,
            override_ret: None,
            override_body: None,
            trailing_args: Vec::new(),
            attrs: Vec::new(),
        }
    }

    /// Sets the request value type the method takes.
    /// See [`request`](Self::request).
    #[must_use]
    pub fn with_request(mut self, request: Type) -> Self {
        self.request = Some(request);
        self
    }

    /// Sets the wire body type, for a request that is encoded as another type.
    /// See [`encode_as`](Self::encode_as).
    #[must_use]
    pub fn with_encode_as(mut self, encode_as: TokenStream) -> Self {
        self.encode_as = Some(encode_as);
        self
    }

    /// Sets the item type of a streamed request.
    /// See [`req_item`](Self::req_item).
    #[must_use]
    pub fn with_req_item(mut self, req_item: Type) -> Self {
        self.req_item = Some(req_item);
        self
    }

    /// Sets the item type of a streamed response.
    /// See [`resp_item`](Self::resp_item).
    #[must_use]
    pub fn with_resp_item(mut self, resp_item: Type) -> Self {
        self.resp_item = Some(resp_item);
        self
    }

    /// Sets the decoded error body type.
    /// See [`error_ty`](Self::error_ty).
    #[must_use]
    pub fn with_error_ty(mut self, error_ty: TokenStream) -> Self {
        self.error_ty = Some(error_ty);
        self
    }

    /// Sets the parameters before the request, each a name and a type.
    /// See [`extra_args`](Self::extra_args).
    #[must_use]
    pub fn with_extra_args(mut self, extra_args: Vec<(Ident, TokenStream)>) -> Self {
        self.extra_args = extra_args;
        self
    }

    /// Sets the request envelope type.
    /// See [`request_envelope`](Self::request_envelope).
    #[must_use]
    pub fn with_request_envelope(mut self, request_envelope: TokenStream) -> Self {
        self.request_envelope = Some(request_envelope);
        self
    }

    /// Sets the expression that builds the request envelope.
    /// See [`request_builder`](Self::request_builder).
    #[must_use]
    pub fn with_request_builder(mut self, request_builder: TokenStream) -> Self {
        self.request_builder = Some(request_builder);
        self
    }

    /// Sets the response envelope type, which the method returns.
    /// See [`response_envelope`](Self::response_envelope).
    #[must_use]
    pub fn with_response_envelope(mut self, response_envelope: TokenStream) -> Self {
        self.response_envelope = Some(response_envelope);
        self
    }

    /// Sets the function that maps the response before the method returns it.
    /// See [`response_mapper`](Self::response_mapper).
    #[must_use]
    pub fn with_response_mapper(mut self, response_mapper: TokenStream) -> Self {
        self.response_mapper = Some(response_mapper);
        self
    }

    /// Replaces the where-clause of the method.
    /// See [`override_bounds`](Self::override_bounds).
    #[must_use]
    pub fn with_override_bounds(mut self, override_bounds: TokenStream) -> Self {
        self.override_bounds = Some(override_bounds);
        self
    }

    /// Replaces the return type of the method.
    /// See [`override_ret`](Self::override_ret).
    #[must_use]
    pub fn with_override_ret(mut self, override_ret: TokenStream) -> Self {
        self.override_ret = Some(override_ret);
        self
    }

    /// Replaces the body of the method.
    /// See [`override_body`](Self::override_body).
    #[must_use]
    pub fn with_override_body(mut self, override_body: TokenStream) -> Self {
        self.override_body = Some(override_body);
        self
    }

    /// Sets the parameters after the request, each a name and a type.
    /// See [`trailing_args`](Self::trailing_args).
    #[must_use]
    pub fn with_trailing_args(mut self, trailing_args: Vec<(Ident, TokenStream)>) -> Self {
        self.trailing_args = trailing_args;
        self
    }

    /// Sets the attributes of the method.
    /// See [`attrs`](Self::attrs).
    #[must_use]
    pub fn with_attrs(mut self, attrs: Vec<TokenStream>) -> Self {
        self.attrs = attrs;
        self
    }
}
