//! Semi-tolerant YAML concrete syntax tree parser.
//!
//! ## Usage
//!
//! ```
//! let code = "";
//! let arena = yaml_parser::Arena::new();
//! match yaml_parser::parse(code, &arena) {
//!     Ok(tree) => println!("{tree:#?}"),
//!     Err(err) => eprintln!("{err}"),
//! };
//! ```
//!
//! The tree lives in the arena, and its tokens' text is a slice of the code.
//!
//! To build AST from CST:
//!
//! ```
//! use yaml_parser::{Arena, AstNode, ast::Root, parse};
//!
//! let code = "";
//! let arena = Arena::new();
//! let tree = parse(code, &arena).unwrap();
//! let ast = Root::cast(tree);
//! assert!(matches!(ast, Some(Root { .. })));
//! ```

pub use self::error::SyntaxError;
pub use self::tree::{
    AstChildren, AstNode, Direction, SiblingsWithTokens, SyntaxElement, SyntaxElementChildren,
    SyntaxNode, SyntaxToken,
};
use self::{
    error::{PResult, ParseErr},
    indent::ParserExt as _,
    scan::{multispace1, space1},
    set_state::ParserExt as _,
    tree::Green,
    verify_state::verify_state,
};
use bumpalo::{Bump, collections::Vec as BVec};
use winnow::{
    ModalParser, Parser,
    ascii::{digit1, line_ending},
    combinator::{
        alt, cond, cut_err, dispatch, eof, fail, not, opt, peek, preceded, repeat, repeat_till,
        terminated, trace,
    },
    error::{StrContext, StrContextValue},
    stream::{Stateful, Stream as _},
    token::{any, none_of, one_of, take_till, take_while},
};

pub mod ast;
mod error;
mod indent;
mod scan;
mod set_state;
pub mod tree;
mod verify_state;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[allow(non_camel_case_types)]
#[allow(clippy::upper_case_acronyms)]
#[repr(u16)]
/// Syntax kind enum for nodes and tokens.
pub enum SyntaxKind {
    // SyntaxToken
    WHITESPACE = 0,
    COMMENT,
    L_BRACE,
    R_BRACE,
    L_BRACKET,
    R_BRACKET,
    AMPERSAND,
    ASTERISK,
    COLON,
    COMMA,
    EXCLAMATION_MARK,
    PLUS,
    MINUS,
    QUESTION_MARK,
    BAR,
    PERCENT,
    INDENT_INDICATOR,
    GREATER_THAN,
    VERBATIM_TAG,
    TAG_CHAR,
    TAG_HANDLE_NAMED,
    TAG_HANDLE_SECONDARY,
    TAG_HANDLE_PRIMARY,
    TAG_PREFIX,
    ANCHOR_NAME,
    DOUBLE_QUOTED_SCALAR,
    SINGLE_QUOTED_SCALAR,
    PLAIN_SCALAR,
    BLOCK_SCALAR_TEXT,
    DIRECTIVES_END,
    DIRECTIVE_NAME,
    YAML_VERSION,
    DIRECTIVE_PARAM,
    DOCUMENT_END,

    // SyntaxNode
    PROPERTIES,
    TAG_PROPERTY,
    TAG_HANDLE,
    SHORTHAND_TAG,
    NON_SPECIFIC_TAG,
    ANCHOR_PROPERTY,
    ALIAS,
    FLOW_SEQ,
    FLOW_SEQ_ENTRIES,
    FLOW_SEQ_ENTRY,
    FLOW_MAP,
    FLOW_MAP_ENTRIES,
    FLOW_MAP_ENTRY,
    FLOW_MAP_KEY,
    FLOW_MAP_VALUE,
    FLOW_PAIR,
    FLOW,
    CHOMPING_INDICATOR,
    BLOCK_SCALAR,
    BLOCK_SEQ,
    BLOCK_SEQ_ENTRY,
    BLOCK_MAP,
    BLOCK_MAP_ENTRY,
    BLOCK_MAP_KEY,
    BLOCK_MAP_VALUE,
    BLOCK,
    YAML_DIRECTIVE,
    TAG_DIRECTIVE,
    RESERVED_DIRECTIVE,
    DIRECTIVE,
    DOCUMENT,

    ROOT,
}
use SyntaxKind::*;

type GreenElement<'s> = Green<'s>;
/// Comments and whitespace between other nodes and tokens, collected in the arena.
type Trivias<'s> = BVec<'s, GreenElement<'s>>;
type GreenResult<'s> = PResult<GreenElement<'s>>;
type Input<'s> = Stateful<&'s str, State<'s>>;

/// What the parser builds the tree with: the arena, and the code that the tokens are slices of.
#[derive(Clone, Copy, Debug)]
struct Builder<'s> {
    arena: &'s Bump,
    source: &'s str,
}

fn tok(kind: SyntaxKind, text: &str) -> GreenElement<'_> {
    Green::Token(kind, text)
}
fn node<'s, I>(b: Builder<'s>, kind: SyntaxKind, children: I) -> GreenElement<'s>
where
    I: IntoIterator<Item = GreenElement<'s>>,
    I::IntoIter: ExactSizeIterator,
{
    let children = b.arena.alloc_slice_fill_iter(children);
    tree::new_node(b.arena, b.source, kind, children)
}
/// Like `node`, for children collected in the arena, which become the node's without copying.
fn node_vec<'s>(
    b: Builder<'s>,
    kind: SyntaxKind,
    children: BVec<'s, GreenElement<'s>>,
) -> GreenElement<'s> {
    tree::new_node(b.arena, b.source, kind, children.into_bump_slice())
}
fn push<'s>(mut trivias: Trivias<'s>, trivia: GreenElement<'s>) -> Trivias<'s> {
    trivias.push(trivia);
    trivias
}
fn ascii_char<'s, const C: char>(
    kind: SyntaxKind,
) -> impl FnMut(&mut Input<'s>) -> GreenResult<'s> {
    debug_assert!(C.is_ascii());
    move |input| C.take().map(|text| tok(kind, text)).parse_next(input)
}

fn tag_property<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    alt((verbatim_tag, shorthand_tag, non_specific_tag))
        .context(StrContext::Label("tag property"))
        .parse_next(input)
        .map(|child| node(b, TAG_PROPERTY, [child]))
}

fn verbatim_tag<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    ("!<", cut_err((take_while(1.., is_url_char), '>')))
        .take()
        .context(StrContext::Label("verbatim tag"))
        .parse_next(input)
        .map(|text| tok(VERBATIM_TAG, text))
}

fn shorthand_tag<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    (
        tag_handle,
        take_while(1.., is_tag_char).map(|text| tok(TAG_CHAR, text)),
    )
        .parse_next(input)
        .map(|(tag_handle, tag_char)| node(b, SHORTHAND_TAG, [tag_handle, tag_char]))
}

fn tag_handle<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    alt((
        ('!', take_while(1.., is_word_char), '!')
            .take()
            .map(|text| tok(TAG_HANDLE_NAMED, text)),
        "!!".map(|text| tok(TAG_HANDLE_SECONDARY, text)),
        "!".map(|text| tok(TAG_HANDLE_PRIMARY, text)),
    ))
    .parse_next(input)
    .map(|child| node(b, TAG_HANDLE, [child]))
}

fn non_specific_tag<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    ascii_char::<'!'>(EXCLAMATION_MARK)
        .parse_next(input)
        .map(|child| node(b, NON_SPECIFIC_TAG, [child]))
}

fn anchor_property<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    (ascii_char::<'&'>(AMPERSAND), cut_err(anchor_name))
        .context(StrContext::Label("anchor property"))
        .parse_next(input)
        .map(|(ampersand, name)| node(b, ANCHOR_PROPERTY, [ampersand, name]))
}

fn properties<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    trace(
        "properties",
        dispatch! {peek(any);
            '&' => (
                anchor_property,
                opt(terminated((stateless_separate, tag_property), peek(not((space1, one_of(['&', '!'])))))),
            ),
            '!' => (
                cut_err(tag_property),
                opt(terminated((stateless_separate, anchor_property), peek(not((space1, one_of(['&', '!'])))))),
            ),
            _ => fail,
        },
    )
    .parse_next(input)
    .map(|(first, second)| {
        let mut children = bumpalo::vec![in b.arena; first];
        if let Some((trivias, second)) = second {
            children.extend(trivias);
            children.push(second);
        }
        node_vec(b, PROPERTIES, children)
    })
}

fn alias<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    (ascii_char::<'*'>(ASTERISK), cut_err(anchor_name))
        .context(StrContext::Label("alias"))
        .parse_next(input)
        .map(|(asterisk, name)| node(b, ALIAS, [asterisk, name]))
}

fn anchor_name<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    scan::take_till_byte(input, 1, |byte| {
        scan::is_flow_indicator(byte) | scan::is_ascii_whitespace(byte)
    })
    .map(|text| tok(ANCHOR_NAME, text))
}

fn double_qouted_scalar<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    trace(
        "double_qouted_scalar",
        ('"', cut_err((scan::double_quoted_text, '"')))
            .take()
            .context(StrContext::Expected(StrContextValue::CharLiteral('"'))),
    )
    .parse_next(input)
    .map(|text| tok(DOUBLE_QUOTED_SCALAR, text))
}

fn single_qouted_scalar<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    trace(
        "single_qouted_scalar",
        ('\'', cut_err((scan::single_quoted_text, '\'')))
            .take()
            .context(StrContext::Expected(StrContextValue::CharLiteral('\''))),
    )
    .parse_next(input)
    .map(|text| tok(SINGLE_QUOTED_SCALAR, text))
}

fn plain_scalar<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let indent = input.state.indent;
    let last_ws_has_nl = input.state.last_ws_has_nl;
    let document_top = input.state.document_top;
    if matches!(
        input.state.bf_ctx,
        BlockFlowCtx::FlowIn | BlockFlowCtx::FlowOut
    ) {
        let safe_in = matches!(input.state.bf_ctx, BlockFlowCtx::FlowIn);
        trace(
            "plain_scalar",
            (
                plain_scalar_one_line,
                repeat::<_, _, (), _, _>(
                    0..,
                    (
                        (
                            multispace1,
                            peek(opt(alt((
                                one_of(move |c: char| {
                                    matches!(c, '\n' | '\r' | '#')
                                        || safe_in && is_flow_indicator(c)
                                })
                                .take(),
                                (
                                    ':',
                                    one_of(move |c: char| {
                                        c.is_ascii_whitespace() || safe_in && is_flow_indicator(c)
                                    }),
                                )
                                    .take(),
                                terminated(alt(("---", "...")), multispace1),
                                eof,
                            )))),
                        )
                            .verify_map(
                                move |(text, peeked): (&str, _)| {
                                    match peeked {
                                        Some("---" | "...") => !text.ends_with(['\n', '\r']),
                                        Some(..) => false,
                                        None => {
                                            if let Some(detected) = detect_ws_indent(text) {
                                                if last_ws_has_nl {
                                                    detected >= indent
                                                } else {
                                                    detected > indent || document_top
                                                }
                                            } else {
                                                true
                                            }
                                        }
                                    }
                                    .then_some(text)
                                },
                            ),
                        plain_scalar_chars,
                    ),
                ),
            )
                .take(),
        )
        .parse_next(input)
        .map(|text| tok(PLAIN_SCALAR, text))
    } else {
        trace("plain_scalar", plain_scalar_one_line.take())
            .parse_next(input)
            .map(|text| tok(PLAIN_SCALAR, text))
    }
}
fn plain_scalar_one_line(input: &mut Input) -> PResult<()> {
    let safe_in = matches!(
        input.state.bf_ctx,
        BlockFlowCtx::FlowIn | BlockFlowCtx::FlowKey
    );
    (
        alt((
            none_of(|c: char| c.is_ascii_whitespace() || is_indicator(c)),
            terminated(
                '-',
                peek(none_of(move |c: char| {
                    c.is_ascii_whitespace() || safe_in && is_flow_indicator(c)
                })),
            ),
            terminated(
                one_of([':', '?']),
                peek(none_of(|c: char| {
                    c.is_ascii_whitespace() || is_flow_indicator(c)
                })),
            ),
        )),
        plain_scalar_chars,
    )
        .take()
        .verify(|line: &str| line != "---")
        .void()
        .parse_next(input)
}
fn plain_scalar_chars(input: &mut Input) -> PResult<()> {
    let bytes = input.input.as_bytes();
    let len = match input.state.bf_ctx {
        BlockFlowCtx::FlowIn | BlockFlowCtx::FlowKey => scan::plain_scalar_chars_len::<true>(bytes),
        _ => scan::plain_scalar_chars_len::<false>(bytes),
    };
    input.next_slice(len);
    Ok(())
}

fn flow_sequence<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    (
        ascii_char::<'['>(L_BRACKET),
        stateless_cmts_or_ws0,
        flow_sequence_entries.set_state(flow_collection_state),
        stateless_cmts_or_ws0,
        ascii_char::<']'>(R_BRACKET),
    )
        .context(StrContext::Expected(StrContextValue::CharLiteral(']')))
        .parse_next(input)
        .map(
            |(l_bracket, leading_trivias, entries, trailing_trivias, r_bracket)| {
                let mut children = BVec::with_capacity_in(3, b.arena);
                children.push(l_bracket);
                children.extend(leading_trivias);
                children.push(entries);
                children.extend(trailing_trivias);
                children.push(r_bracket);
                node_vec(b, FLOW_SEQ, children)
            },
        )
}

fn flow_sequence_entries<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    flow_collection_entries::<']', _>(b, flow_sequence_entry)
        .parse_next(input)
        .map(|children| node_vec(b, FLOW_SEQ_ENTRIES, children))
}

fn flow_sequence_entry<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    alt((
        terminated(flow, peek(not((stateless_cmts_or_ws0, ':')))),
        flow_pair,
    ))
    .parse_next(input)
    .map(|child| node(b, FLOW_SEQ_ENTRY, [child]))
}

fn flow_map<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    (
        ascii_char::<'{'>(L_BRACE),
        stateless_cmts_or_ws0,
        flow_map_entries.set_state(flow_collection_state),
        stateless_cmts_or_ws0,
        ascii_char::<'}'>(R_BRACE),
    )
        .context(StrContext::Expected(StrContextValue::CharLiteral('}')))
        .parse_next(input)
        .map(
            |(l_brace, leading_trivias, entries, trailing_trivias, r_brace)| {
                let mut children = BVec::with_capacity_in(3, b.arena);
                children.push(l_brace);
                children.extend(leading_trivias);
                children.push(entries);
                children.extend(trailing_trivias);
                children.push(r_brace);
                node_vec(b, FLOW_MAP, children)
            },
        )
}

fn flow_map_entries<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    flow_collection_entries::<'}', _>(b, flow_map_entry)
        .parse_next(input)
        .map(|children| node_vec(b, FLOW_MAP_ENTRIES, children))
}

fn flow_map_entry<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    alt((
        (
            opt((flow_map_entry_key, stateless_cmts_or_ws0)),
            ascii_char::<':'>(COLON),
            opt((stateless_cmts_or_ws0, flow)),
        )
            .map(|(key, colon, value)| {
                let mut children = BVec::with_capacity_in(3, b.arena);
                if let Some((key, trivias_before_colon)) = key {
                    children.push(key);
                    children.extend(trivias_before_colon);
                }
                children.push(colon);
                if let Some((trivias_after_colon, value)) = value {
                    children.extend(trivias_after_colon);
                    children.push(node(b, FLOW_MAP_VALUE, [value]));
                }
                node_vec(b, FLOW_MAP_ENTRY, children)
            }),
        flow_map_entry_key.map(|child| node(b, FLOW_MAP_ENTRY, [child])),
    ))
    .parse_next(input)
}

fn flow_pair<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    trace(
        "flow_pair",
        alt((
            (
                dispatch! {peek((any, any));
                    ('?', ' ' | '\t' | '\n' | '\r') => flow_map_entry_key,
                    _ => fail,
                },
                opt((
                    stateless_cmts_or_ws0,
                    ascii_char::<':'>(COLON),
                    opt((stateless_cmts_or_ws0, flow)),
                )),
            )
                .map(|(key, value)| {
                    let mut children = BVec::with_capacity_in(3, b.arena);
                    children.push(key);
                    if let Some((trivias, colon, value)) = value {
                        children.extend(trivias);
                        children.push(colon);
                        if let Some((trivias_after_colon, value)) = value {
                            children.extend(trivias_after_colon);
                            children.push(node(b, FLOW_MAP_VALUE, [value]));
                        }
                    }
                    node_vec(b, FLOW_PAIR, children)
                }),
            (
                opt((
                    flow_map_entry_key.set_state(|state| state.bf_ctx = BlockFlowCtx::FlowKey),
                    stateless_cmts_or_ws0,
                )),
                ascii_char::<':'>(COLON),
                opt((stateless_cmts_or_ws0, flow)),
            )
                .map(|(key, colon, value)| {
                    let mut children = BVec::with_capacity_in(3, b.arena);
                    if let Some((key, trivias)) = key {
                        children.push(key);
                        children.extend(trivias);
                    }
                    children.push(colon);
                    if let Some((trivias_after_colon, value)) = value {
                        children.extend(trivias_after_colon);
                        children.push(node(b, FLOW_MAP_VALUE, [value]));
                    }
                    node_vec(b, FLOW_PAIR, children)
                }),
        )),
    )
    .parse_next(input)
}

fn flow_map_entry_key<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    alt((
        flow.map(|child| node(b, FLOW_MAP_KEY, [child])),
        (
            ascii_char::<'?'>(QUESTION_MARK),
            opt((stateless_cmts_or_ws1, flow)),
        )
            .map(|(question_mark, key)| {
                let mut children = BVec::with_capacity_in(3, b.arena);
                children.push(question_mark);
                if let Some((trivias, key)) = key {
                    children.extend(trivias);
                    children.push(key);
                }
                node_vec(b, FLOW_MAP_KEY, children)
            }),
    ))
    .parse_next(input)
}

fn flow_collection_entries<'s, const END: char, Entry>(
    b: Builder<'s>,
    entry: Entry,
) -> impl ModalParser<Input<'s>, BVec<'s, GreenElement<'s>>, ParseErr>
where
    Entry: ModalParser<Input<'s>, GreenElement<'s>, ParseErr>,
{
    repeat(
        0..,
        (
            stateless_cmts_or_ws0,
            entry,
            alt((
                (stateless_cmts_or_ws0, ascii_char::<','>(COMMA)).map(Some),
                peek((stateless_cmts_or_ws0, END)).value(None),
            )),
        ),
    )
    .fold(
        move || BVec::new_in(b.arena),
        |mut children, (trivias, entry, comma)| {
            children.reserve(3);
            children.extend(trivias);
            children.push(entry);
            if let Some((trivias, comma)) = comma {
                children.extend(trivias);
                children.push(comma);
            }
            children
        },
    )
}

fn flow_content<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    trace(
        "flow_content",
        dispatch! {peek(any);
            '"' => double_qouted_scalar,
            '\'' => single_qouted_scalar,
            '[' => flow_sequence,
            '{' => flow_map,
            _ => plain_scalar,
        },
    )
    .parse_next(input)
}

fn flow<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    trace("flow", dispatch! {peek(any);
        '*' => alias.map(|child| node(b, FLOW, [child])),
        '&' | '!' => (properties, opt((stateless_separate, flow_content))).map(|(properties, content)| {
            let mut children = BVec::with_capacity_in(3, b.arena);
            children.push(properties);
            if let Some((trivias, content)) = content {
                children.extend(trivias);
                children.push(content);
            }
            node_vec(b, FLOW, children)
        }),
        _ => flow_content.map(|child| node(b, FLOW, [child])),
    })
    .parse_next(input)
}

fn block_scalar<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    let base_indent = input.state.prev_indent.unwrap_or(input.state.indent);
    let document_top = input.state.document_top;
    (
        (alt((ascii_char::<'|'>(BAR), ascii_char::<'>'>(GREATER_THAN)))),
        opt(alt((
            (indent_indicator, opt(chomping_indicator)).map(
                |((indent_token, indent_value), chomping)| {
                    (indent_token, chomping, Some(indent_value))
                },
            ),
            (chomping_indicator, opt(indent_indicator)).map(|(chomping, indent)| {
                let (indent_token, indent_value) = indent.unzip();
                (chomping, indent_token, indent_value)
            }),
        )))
        .context(StrContext::Label("block scalar header")),
        opt(space),
        opt(comment),
        peek(opt(linebreaks_or_spaces.verify_map(detect_ws_indent))),
    )
        .flat_map(|(style, indicator, space, comment, mut indent)| {
            let mut children = BVec::with_capacity_in(3, b.arena);
            children.push(style);
            if let Some(indicator) = indicator {
                children.push(indicator.0);
                if let Some(token) = indicator.1 {
                    children.push(token);
                }
                if let Some(indent_value) = indicator.2 {
                    indent = Some(base_indent + indent_value);
                }
            }
            if let Some(space) = space {
                children.push(space);
            }
            if let Some(comment) = comment {
                children.push(comment);
            }
            let indent = indent.unwrap_or_default();
            cond(
                indent > base_indent || document_top,
                repeat::<_, _, (), _, _>(
                    0..,
                    (
                        linebreaks_or_spaces.verify(move |text: &str| {
                            detect_ws_indent(text).is_some_and(|detected| detected >= indent)
                        }),
                        scan::till_line_ending,
                    )
                        .verify(|(ws, line): &(&str, _)| {
                            !line.is_empty()
                                && !(ws.ends_with(['\n', '\r'])
                                    && (*line == "..." || *line == "---"))
                        }),
                )
                .take(),
            )
            .map(move |text| {
                let mut children = children.clone();
                if let Some(text) = text {
                    children.push(tok(BLOCK_SCALAR_TEXT, text));
                }
                node_vec(b, BLOCK_SCALAR, children)
            })
        })
        .parse_next(input)
}
fn indent_indicator<'s>(input: &mut Input<'s>) -> PResult<(GreenElement<'s>, usize)> {
    one_of(|c: char| c.is_ascii_digit())
        .take()
        .map(|text: &str| {
            let value = usize::from(text.as_bytes()[0] - b'0');
            (tok(INDENT_INDICATOR, text), value)
        })
        .parse_next(input)
}
fn chomping_indicator<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    dispatch! {peek(any);
        '+' => ascii_char::<'+'>(PLUS),
        '-' => ascii_char::<'-'>(MINUS),
        ' ' | '\n' | '\t' | '\r' => fail,
        _ => cut_err(fail),
    }
    .parse_next(input)
    .map(|child| node(b, CHOMPING_INDICATOR, [child]))
}

fn block_sequence<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    trace(
        "block_sequence",
        (
            block_sequence_entry,
            repeat(0.., (cmts_or_ws1.verify_indent(), block_sequence_entry)),
            block_collection_trailing_trivias(input.state.indent),
        ),
    )
    .parse_next(input)
    .map(|(first, rest, trailing_trivias): (_, Vec<_>, _)| {
        let mut children = BVec::with_capacity_in(1 + rest.len(), b.arena);
        children.push(first);
        for (trivias, entry) in rest {
            children.extend(trivias);
            children.push(entry);
        }
        trailing_trivias.into_iter().for_each(|(ws, comment)| {
            children.push(ws);
            children.push(comment);
        });
        node_vec(b, BLOCK_SEQ, children)
    })
}

fn block_sequence_entry<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    let indent = input.state.indent;
    trace(
        "block_sequence_entry",
        (
            ascii_char::<'-'>(MINUS)
                .context(StrContext::Expected(StrContextValue::CharLiteral('-'))),
            alt((
                block_compact_collection,
                (
                    terminated(
                        cmts_or_ws1.store_prev_indent().track_indent(),
                        verify_state(move |state| state.indent >= indent),
                    ),
                    block,
                )
                    .map(Some),
                peek((opt(space1), opt(comment), alt((line_ending, eof)))).value(None),
            ))
            .set_state(|state| {
                state.bf_ctx = BlockFlowCtx::BlockIn;
                state.document_top = false;
            }),
        ),
    )
    .parse_next(input)
    .map(|(minus, value)| {
        if let Some((ws, value)) = value {
            let mut children = BVec::with_capacity_in(3, b.arena);
            children.push(minus);
            children.extend(ws);
            children.push(value);
            node_vec(b, BLOCK_SEQ_ENTRY, children)
        } else {
            node(b, BLOCK_SEQ_ENTRY, [minus])
        }
    })
}

fn block_compact_collection<'s>(
    input: &mut Input<'s>,
) -> PResult<Option<(Trivias<'s>, GreenElement<'s>)>> {
    let b = input.state.b;
    let original_state = input.state.clone();
    let result = (
        space_before_block_compact_collection.track_indent(),
        alt((block_sequence, block_map)),
    )
        .map(|(space, collection)| {
            Some((
                bumpalo::vec![in b.arena; space],
                node(b, BLOCK, [collection]),
            ))
        })
        .parse_next(input);
    input.state = original_state;
    result
}
fn space_before_block_compact_collection<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let (space, text) = space.with_taken().parse_next(input)?;
    input.state.prev_indent = Some(input.state.indent);
    input.state.indent += text.len() + 1;
    Ok(space)
}

fn block_map<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    let indent = input.state.indent;
    trace(
        "block_map",
        (
            alt((block_map_implicit_entry, block_map_explicit_entry)),
            repeat(
                0..,
                (
                    terminated(
                        terminated(cmts_or_ws1, verify_state(|state| state.last_ws_has_nl)),
                        verify_state(move |state| state.indent == indent),
                    ),
                    alt((block_map_implicit_entry, block_map_explicit_entry)),
                ),
            ),
            block_collection_trailing_trivias(indent),
        ),
    )
    .parse_next(input)
    .map(|(first, rest, trailing_trivias): (_, Vec<_>, _)| {
        let mut children = BVec::with_capacity_in(1 + rest.len(), b.arena);
        children.push(first);
        for (trivias, entry) in rest {
            children.extend(trivias);
            children.push(entry);
        }
        trailing_trivias.into_iter().for_each(|(ws, comment)| {
            children.push(ws);
            children.push(comment);
        });
        node_vec(b, BLOCK_MAP, children)
    })
}

fn block_map_explicit_entry<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    trace(
        "block_map_explicit_entry",
        (
            trace(
                "block_map_explicit_key",
                block_map_explicit_key.store_prev_indent(),
            ),
            opt((
                cmts_or_ws1,
                ascii_char::<':'>(COLON),
                alt((
                    block_compact_collection,
                    opt((cmts_or_ws1.track_indent(), block)),
                )),
            ))
            .set_state(|state| state.bf_ctx = BlockFlowCtx::BlockOut),
        )
            .set_state(|state| state.document_top = false),
    )
    .parse_next(input)
    .map(|(key, value)| {
        if let Some((trivias_before_colon, colon, value)) = value {
            let mut children = BVec::with_capacity_in(3, b.arena);
            children.push(key);
            children.extend(trivias_before_colon);
            children.push(colon);
            if let Some((trivias_after_colon, value)) = value {
                children.extend(trivias_after_colon);
                children.push(node(b, BLOCK_MAP_VALUE, [value]));
            }
            node_vec(b, BLOCK_MAP_ENTRY, children)
        } else {
            node(b, BLOCK_MAP_ENTRY, [key])
        }
    })
}

fn block_map_explicit_key<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    (
        ascii_char::<'?'>(QUESTION_MARK),
        alt((
            block_compact_collection,
            (
                cmts_or_ws1.track_indent(),
                block.set_state(|state| state.bf_ctx = BlockFlowCtx::BlockOut),
            )
                .map(Some),
            line_ending.value(None),
        )),
    )
        .parse_next(input)
        .map(|(question_mark, key)| {
            if let Some((trivias, key)) = key {
                let mut children = BVec::with_capacity_in(3, b.arena);
                children.push(question_mark);
                children.extend(trivias);
                children.push(key);
                node_vec(b, BLOCK_MAP_KEY, children)
            } else {
                node(b, BLOCK_MAP_KEY, [question_mark])
            }
        })
}

fn block_map_implicit_entry<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    trace(
        "block_map_implicit_entry",
        (
            opt((block_map_implicit_key.store_prev_indent(), opt(space))),
            ascii_char::<':'>(COLON),
            opt((
                cmts_or_ws1.track_indent(),
                block.set_state(|state| state.bf_ctx = BlockFlowCtx::BlockOut),
            )),
        )
            .set_state(|state| state.document_top = false),
    )
    .parse_next(input)
    .map(|(key, colon, value)| {
        let mut children = BVec::with_capacity_in(4, b.arena);
        if let Some((key, space)) = key {
            children.push(key);
            if let Some(space) = space {
                children.push(space);
            }
        }
        children.push(colon);
        if let Some((trivias, value)) = value {
            children.extend(trivias);
            children.push(node(b, BLOCK_MAP_VALUE, [value]));
        }
        node_vec(b, BLOCK_MAP_ENTRY, children)
    })
}

fn block_map_implicit_key<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    trace(
        "block_map_implicit_key",
        flow.set_state(|state| state.bf_ctx = BlockFlowCtx::BlockKey),
    )
    .parse_next(input)
    .map(|child| node(b, BLOCK_MAP_KEY, [child]))
}

fn block_collection_trailing_trivias<'s>(
    indent: usize,
) -> impl ModalParser<Input<'s>, Vec<(GreenElement<'s>, GreenElement<'s>)>, ParseErr> {
    // 1. We don't use `verify_indent` or `state.prev_indent` because they were changed after
    //    the last entry. Comments and whitespaces will be parsed after each entry but they're
    //    discarded because there're no entries any more, but state is still changed.
    // 2. Top-level comments shouldn't be included in block collection.
    let verify = verify_state(move |state| state.indent == indent && !state.document_top);
    repeat(0.., (terminated(ws, verify), comment))
}

fn block<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    let mut bf_ctx = |input: &mut Input| -> PResult<_> { Ok(input.state.bf_ctx.clone()) };

    trace(
        "block",
        alt((
            (
                opt((
                    properties,
                    terminated(
                        cmts_or_ws1.track_indent(),
                        alt((
                            verify_state(|state| state.last_ws_has_nl),
                            peek(one_of(['|', '>'])).void(),
                        )),
                    ),
                )),
                alt((
                    dispatch! {bf_ctx;
                        BlockFlowCtx::BlockIn => block_sequence.require_deeper_indent(),
                        _ => preceded(
                            verify_state(|state| state.prev_indent.is_some_and(|prev_indent| state.indent >= prev_indent)),
                            block_sequence,
                        ),
                    },
                    dispatch! {bf_ctx;
                        BlockFlowCtx::BlockOut => block_map.require_deeper_indent(),
                        _ => block_map,
                    },
                    trace("block_scalar", block_scalar),
                )),
            )
                .map(|(properties, block)| {
                    let mut children = BVec::with_capacity_in(3, b.arena);
                    if let Some((properties, trivias)) = properties {
                        children.push(properties);
                        children.extend(trivias);
                    }
                    children.push(block);
                    node_vec(b, BLOCK, children)
                }),
            flow.require_deeper_indent()
                .set_state(|state| state.bf_ctx = BlockFlowCtx::FlowOut),
            properties.map(|child| node(b, BLOCK, [child])),
        )),
    )
    .parse_next(input)
}

fn directives_end<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    terminated("---", peek(multispace1))
        .map(|text| tok(DIRECTIVES_END, text))
        .parse_next(input)
}

fn yaml_directive<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    ("YAML", space, (digit1, '.', digit1).take())
        .parse_next(input)
        .map(|(name, space, version)| {
            node(
                b,
                YAML_DIRECTIVE,
                [tok(DIRECTIVE_NAME, name), space, tok(YAML_VERSION, version)],
            )
        })
}

fn tag_directive<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    ("TAG", space, tag_handle, space, tag_prefix)
        .parse_next(input)
        .map(|(name, space1, tag_handle, space2, tag_prefix)| {
            node(
                b,
                TAG_DIRECTIVE,
                [
                    tok(DIRECTIVE_NAME, name),
                    space1,
                    tag_handle,
                    space2,
                    tag_prefix,
                ],
            )
        })
}
fn tag_prefix<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    (
        one_of(|c| c == '!' || is_tag_char(c)),
        take_while(0.., is_url_char),
    )
        .take()
        .parse_next(input)
        .map(|text| tok(TAG_PREFIX, text))
}

fn reserved_directive<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    (
        take_till(1.., |c: char| c.is_ascii_whitespace()),
        opt((
            space,
            repeat::<_, _, (), _, _>(
                0..,
                alt((
                    take_till(1.., |c: char| c.is_ascii_whitespace()),
                    terminated(space1, peek(none_of('#'))),
                )),
            )
            .take(),
        )),
    )
        .parse_next(input)
        .map(|(name, param)| {
            let mut children = bumpalo::vec![in b.arena; tok(DIRECTIVE_NAME, name)];
            if let Some((space, param)) = param {
                children.push(space);
                children.push(tok(DIRECTIVE_PARAM, param));
            }
            node_vec(b, RESERVED_DIRECTIVE, children)
        })
}

fn directive<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    (
        ascii_char::<'%'>(PERCENT),
        cut_err(alt((yaml_directive, tag_directive, reserved_directive))),
    )
        .context(StrContext::Label("directive"))
        .parse_next(input)
        .map(|(percent, directive)| node(b, DIRECTIVE, [percent, directive]))
}

fn document<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let b = input.state.b;
    let prev_document_finished = input.state.prev_document_finished;
    alt((
        (
            repeat(1.., (directive, cmts_or_ws0)),
            directives_end,
            opt((cmts_or_ws0, top_level_block.store_prev_indent())),
            opt((cmts_or_ws1, document_end)),
        )
            .map(
                |(directives, directives_end, block, document_end): (Vec<_>, _, _, _)| {
                    let mut children = BVec::with_capacity_in(3 + directives.len(), b.arena);
                    directives.into_iter().for_each(|(directive, trivias)| {
                        children.push(directive);
                        children.extend(trivias);
                    });
                    children.push(directives_end);
                    if let Some((trivias, block)) = block {
                        children.extend(trivias);
                        children.push(block);
                    }
                    if let Some((trivias, document_end)) = document_end {
                        children.extend(trivias);
                        children.push(document_end);
                    }
                    node_vec(b, DOCUMENT, children)
                },
            ),
        document_end.map(|child| node(b, DOCUMENT, [child])),
        (
            cut_err(
                opt((directives_end, cmts_or_ws0))
                    .verify(move |end| end.is_some() || prev_document_finished)
                    .context(StrContext::Expected(StrContextValue::StringLiteral("..."))),
            ),
            top_level_block.store_prev_indent(),
            opt((cmts_or_ws1, document_end)),
        )
            .map(|(directives_end, block, document_end)| {
                let mut children = BVec::with_capacity_in(1, b.arena);
                if let Some((end, trivias)) = directives_end {
                    children.push(end);
                    children.extend(trivias);
                }
                children.push(block);
                if let Some((trivias, document_end)) = document_end {
                    children.extend(trivias);
                    children.push(document_end);
                }
                node_vec(b, DOCUMENT, children)
            }),
        (directives_end, opt((cmts_or_ws1, document_end))).map(|(directives_end, document_end)| {
            let mut children = bumpalo::vec![in b.arena; directives_end];
            if let Some((trivias, document_end)) = document_end {
                children.extend(trivias);
                children.push(document_end);
            }
            node_vec(b, DOCUMENT, children)
        }),
    ))
    .parse_next(input)
}
fn top_level_block<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let result = preceded(
        not("..."),
        block.set_state(|state| {
            state.bf_ctx = BlockFlowCtx::BlockIn;
            state.document_top = true;
        }),
    )
    .parse_next(input);
    if result.is_ok() {
        input.state.prev_document_finished = false;
    }
    result
}

fn document_end<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    match "...".parse_next(input) {
        Ok(text) => {
            input.state.prev_document_finished = true;
            Ok(tok(DOCUMENT_END, text))
        }
        Err(err) => Err(err),
    }
}

fn root<'s>(input: &mut Input<'s>) -> PResult<SyntaxNode<'s>> {
    let b = input.state.b;
    // `eof` parser is required because winnow will still try to parse the input even if it's empty,
    // but the validation of `directives_end` will fail since there's no input.
    repeat_till(0.., alt((cmt_or_ws, document)), eof)
        .parse_next(input)
        .map(|(children, _): (Vec<_>, _)| SyntaxNode::from_green(node(b, ROOT, children)))
}

fn comment<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    ('#', scan::till_line_ending)
        .take()
        .parse_next(input)
        .map(|text| tok(COMMENT, text))
}

fn space<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let text = space1.parse_next(input)?;
    input.state.last_ws_has_nl = false;
    Ok(tok(WHITESPACE, text))
}
/// Without tabs.
fn linebreaks_or_spaces<'s>(input: &mut Input<'s>) -> PResult<&'s str> {
    scan::linebreaks_or_spaces(input)
}
fn ws<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    let text = multispace1.parse_next(input)?;
    if let Some(indent) = detect_ws_indent(text) {
        input.state.indent = indent;
        input.state.last_ws_has_nl = true;
    } else {
        input.state.last_ws_has_nl = false;
    }
    Ok(tok(WHITESPACE, text))
}

/// Parse single comment or whitespace.
fn cmt_or_ws<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    trace(
        "cmt_or_ws",
        dispatch! {peek(any);
            ' ' | '\n' | '\t' | '\r' => ws,
            '#' => comment,
            _ => fail,
        },
    )
    .parse_next(input)
}
/// Parse zero or more comments or whitespaces.
fn cmts_or_ws0<'s>(input: &mut Input<'s>) -> PResult<Trivias<'s>> {
    let b = input.state.b;
    repeat(0.., cmt_or_ws)
        .fold(|| BVec::new_in(b.arena), push)
        .parse_next(input)
}
/// Parse one or more comments or whitespaces.
fn cmts_or_ws1<'s>(input: &mut Input<'s>) -> PResult<Trivias<'s>> {
    let b = input.state.b;
    repeat(1.., cmt_or_ws)
        .fold(|| BVec::new_in(b.arena), push)
        .parse_next(input)
}
/// Parse one or more comments or whitespaces without updating state.
fn stateless_cmt_or_ws<'s>(input: &mut Input<'s>) -> GreenResult<'s> {
    trace(
        "stateless_cmt_or_ws",
        dispatch! {peek(any);
            ' ' | '\n' | '\t' | '\r' => multispace1.map(|text| tok(WHITESPACE, text)),
            '#' => comment,
            _ => fail,
        },
    )
    .parse_next(input)
}
/// Parse zero or more comments or whitespaces without updating state.
fn stateless_cmts_or_ws0<'s>(input: &mut Input<'s>) -> PResult<Trivias<'s>> {
    let b = input.state.b;
    repeat(0.., stateless_cmt_or_ws)
        .fold(|| BVec::new_in(b.arena), push)
        .parse_next(input)
}
/// Parse one or more comments or whitespaces without updating state.
fn stateless_cmts_or_ws1<'s>(input: &mut Input<'s>) -> PResult<Trivias<'s>> {
    let b = input.state.b;
    repeat(1.., stateless_cmt_or_ws)
        .fold(|| BVec::new_in(b.arena), push)
        .parse_next(input)
}
/// Parse "s-separate" rule of YAML spec without updating state.
fn stateless_separate<'s>(input: &mut Input<'s>) -> PResult<Trivias<'s>> {
    let b = input.state.b;
    if matches!(
        input.state.bf_ctx,
        BlockFlowCtx::FlowKey | BlockFlowCtx::BlockKey
    ) {
        space1
            .parse_next(input)
            .map(|text| bumpalo::vec![in b.arena; tok(WHITESPACE, text)])
    } else {
        stateless_cmts_or_ws1.parse_next(input)
    }
}

/// The memory that syntax trees are parsed into.
///
/// A tree borrows the arena it's parsed into, and its memory is freed when the arena is reset or
/// dropped. Keep one arena around to reuse its memory for every file, and drop it to free that
/// memory.
#[derive(Debug, Default)]
pub struct Arena {
    bump: Bump,
}

impl Arena {
    pub fn new() -> Self {
        Self::default()
    }

    /// Frees the trees that were parsed into the arena, keeping its largest chunk of memory to
    /// reuse.
    pub fn reset(&mut self) {
        self.bump.reset();
    }

    /// The bytes that the arena has allocated, including those it can reuse.
    pub fn allocated_bytes(&self) -> usize {
        self.bump.allocated_bytes()
    }
}

/// Parse the given YAML code into CST, which lives in `arena`.
pub fn parse<'a>(code: &'a str, arena: &'a Arena) -> Result<SyntaxNode<'a>, SyntaxError> {
    let code = code.trim_start_matches('\u{feff}');
    let base_indent = detect_base_indent(code).unwrap_or_default();
    let input = Stateful {
        input: code,
        state: State {
            b: Builder {
                arena: &arena.bump,
                source: code,
            },
            prev_indent: None,
            indent: base_indent,
            tracked_indents: 1 << base_indent,
            last_ws_has_nl: false,
            bf_ctx: BlockFlowCtx::BlockIn,
            document_top: true,
            prev_document_finished: true,
        },
    };
    root.parse(input).map_err(SyntaxError::from)
}

const CHAR_LOOKUP: [u8; 256] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 5, 1, 5, 4, 5, 5, 5, 4, 4, 5, 4, 7, 5, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 4, 0, 4, 1, 5,
    4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 7, 0, 7, 0, 4,
    0, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 3, 1, 3, 4, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
fn is_indicator(c: char) -> bool {
    c.is_ascii() && CHAR_LOOKUP[c as usize] & 1 != 0
}
fn is_flow_indicator(c: char) -> bool {
    c.is_ascii() && CHAR_LOOKUP[c as usize] & 2 != 0
}
fn is_url_char(c: char) -> bool {
    c.is_ascii() && CHAR_LOOKUP[c as usize] & 4 != 0
}
fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-'
}
fn is_tag_char(c: char) -> bool {
    is_url_char(c) && c != '!' && !is_flow_indicator(c)
}

fn detect_base_indent(code: &str) -> Option<usize> {
    code.find(|c: char| !c.is_ascii_whitespace())
        .map(|first_contentful| {
            let first_linebreak = code[..first_contentful].rfind('\n');
            if let Some(first_linbreak) = first_linebreak {
                (first_contentful - first_linbreak).saturating_sub(1)
            } else {
                first_contentful
            }
        })
}

fn detect_ws_indent(text: &str) -> Option<usize> {
    text.rfind(['\n', '\r']).map(|index| text.len() - index - 1)
}

#[derive(Clone, Debug)]
struct State<'s> {
    b: Builder<'s>,
    prev_indent: Option<usize>,
    indent: usize,
    // Does someone's YAML file has more than 63 columns of indentation?
    tracked_indents: u64,
    // Indicates if the last whitespace token has linebreaks.
    last_ws_has_nl: bool,
    bf_ctx: BlockFlowCtx,
    document_top: bool,
    prev_document_finished: bool,
}

#[derive(Clone, Debug)]
enum BlockFlowCtx {
    BlockIn,
    BlockOut,
    BlockKey,
    FlowIn,
    FlowOut,
    FlowKey,
}

// https://yaml.org/spec/1.2.2/#rule-in-flow
fn flow_collection_state(state: &mut State<'_>) {
    state.bf_ctx = match &state.bf_ctx {
        BlockFlowCtx::FlowOut => BlockFlowCtx::FlowIn,
        BlockFlowCtx::FlowIn => BlockFlowCtx::FlowIn,
        BlockFlowCtx::BlockKey => BlockFlowCtx::FlowKey,
        BlockFlowCtx::FlowKey => BlockFlowCtx::FlowKey,
        ctx => ctx.clone(),
    };
}
