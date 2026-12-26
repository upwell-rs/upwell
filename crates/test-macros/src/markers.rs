//! The marker attributes of a test protocol's operation. Each is written once.

use syn::parse::{Parse, ParseStream};
use syn::{Attribute, Ident, Token, TraitItemFn};
use upwell_macros_core::client::Capability;
use upwell_macros_core::spec::SpecShape;

/// The attributes that mark a method as an operation. Each of them but [`OP`] says more of it, and
/// makes sense on an operation alone.
pub(crate) const MARKERS: [&str; 5] = [OP, AUDITED, SERVER_ONLY, TAGGED, SHAPE];

/// The attribute that marks an operation and says nothing else.
const OP: &str = "op";

/// The attribute that gives an operation a dispatch.
pub(crate) const AUDITED: &str = "audited";

/// The attribute of an operation that no client calls.
const SERVER_ONLY: &str = "server_only";

/// The attribute of an operation whose client has a tagged sibling of its method.
const TAGGED: &str = "tagged";

/// The attribute that gives an operation another shape than a unary one.
const SHAPE: &str = "shape";

/// The key of `#[shape(..)]` that gives the client method another shape than the operation.
const CLIENT: &str = "client";

/// What `#[shape(<shape>)]` or `#[shape(<shape>, client = <shape>)]` says of an operation.
struct ShapeArgs {
    shape: SpecShape,
    client: Option<Capability>,
}

/// How clients call an operation.
#[derive(Clone, Copy)]
pub(crate) struct ClientCall {
    /// The call the client method makes.
    pub(crate) capability: Capability,
    /// Whether the client has a tagged sibling of the method.
    pub(crate) tagged: bool,
}

/// What the markers of an operation, apart from `#[audited]`, say of it.
pub(crate) struct Markers {
    /// The operation's shape.
    pub(crate) shape: SpecShape,
    /// How clients call the operation, or `None` for one that no client calls.
    pub(crate) client: Option<ClientCall>,
}

impl Markers {
    /// Strips the markers of `method`.
    pub(crate) fn take(method: &mut TraitItemFn) -> syn::Result<Self> {
        take_flag(method, OP)?;

        let shape = take_marker(method, SHAPE)?
            .map(|attr| attr.parse_args::<ShapeArgs>())
            .transpose()?;
        let tagged = take_flag(method, TAGGED)?;
        let server_only = take_flag(method, SERVER_ONLY)?;
        let client = shape.as_ref().and_then(|args| args.client);
        let shape = shape.map_or(SpecShape::Unary, |args| args.shape);

        if server_only && (tagged || client.is_some()) {
            return Err(syn::Error::new(
                method.sig.ident.span(),
                "a `#[server_only]` operation has no client method to describe",
            ));
        }

        Ok(Self {
            shape,
            client: (!server_only).then(|| ClientCall {
                capability: client.unwrap_or_else(|| capability(shape)),
                tagged,
            }),
        })
    }
}

impl Parse for ShapeArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let shape = parse_shape(input)?;

        if input.is_empty() {
            return Ok(Self {
                shape,
                client: None,
            });
        }

        input.parse::<Token![,]>()?;

        let key: Ident = input.parse()?;

        if key != CLIENT {
            return Err(syn::Error::new(key.span(), "expected `client = <shape>`"));
        }

        input.parse::<Token![=]>()?;

        Ok(Self {
            shape,
            client: Some(capability(parse_shape(input)?)),
        })
    }
}

/// Parses the name of a [`SpecShape`].
fn parse_shape(input: ParseStream) -> syn::Result<SpecShape> {
    let shape: Ident = input.parse()?;

    match shape.to_string().as_str() {
        "Unary" => Ok(SpecShape::Unary),
        "ServerStreaming" => Ok(SpecShape::ServerStreaming),
        "ClientStreaming" => Ok(SpecShape::ClientStreaming),
        "Bidi" => Ok(SpecShape::Bidi),
        "Message" => Ok(SpecShape::Message),
        _ => Err(syn::Error::new(shape.span(), "unknown shape")),
    }
}

/// The capability that carries an operation of the shape `shape`. The test protocol sends a
/// message as a unary call.
fn capability(shape: SpecShape) -> Capability {
    match shape {
        SpecShape::ServerStreaming => Capability::ServerStreaming,
        SpecShape::ClientStreaming => Capability::ClientStreaming,
        SpecShape::Bidi => Capability::BidiStreaming,
        _ => Capability::Unary,
    }
}

/// Strips the attribute `name` of `method` and returns it, or an error if there are two.
pub(crate) fn take_marker(method: &mut TraitItemFn, name: &str) -> syn::Result<Option<Attribute>> {
    let marker = take_attribute(method, name);

    match take_attribute(method, name) {
        Some(repeat) => Err(syn::Error::new_spanned(
            repeat,
            format!("duplicate `#[{name}]` attribute"),
        )),
        None => Ok(marker),
    }
}

/// Strips the attribute `name` of `method`, which takes no argument, and says whether there was
/// one.
fn take_flag(method: &mut TraitItemFn, name: &str) -> syn::Result<bool> {
    let Some(attr) = take_marker(method, name)? else {
        return Ok(false);
    };

    attr.meta.require_path_only()?;

    Ok(true)
}

/// Strips the first attribute `name` of `method` and returns it.
fn take_attribute(method: &mut TraitItemFn, name: &str) -> Option<Attribute> {
    let index = method
        .attrs
        .iter()
        .position(|attr| attr.path().is_ident(name))?;

    Some(method.attrs.remove(index))
}
