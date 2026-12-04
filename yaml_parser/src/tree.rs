//! Concrete syntax tree, which lives in an arena.
//!
//! Nodes are allocated in an [`Arena`](crate::Arena) and refer to each other, so the tree can be
//! walked in any direction without allocating. Tokens are kept within their parent node, and
//! their text is a slice of the parsed source.

use crate::SyntaxKind;
use std::cell::Cell;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

/// A node of the tree.
#[derive(Clone, Copy)]
pub struct SyntaxNode<'a>(&'a NodeData<'a>);

/// A token of the tree, which is kept within its parent node.
#[derive(Clone, Copy)]
pub struct SyntaxToken<'a> {
    parent: &'a NodeData<'a>,
    index: u32,
}

/// A node or a token.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyntaxElement<'a> {
    Node(SyntaxNode<'a>),
    Token(SyntaxToken<'a>),
}

/// The direction to walk the siblings of a node or token in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Next,
    Prev,
}

impl<'a> SyntaxNode<'a> {
    pub(crate) fn from_green(green: Green<'a>) -> Self {
        match green {
            Green::Node(node) => SyntaxNode(node),
            Green::Token(..) => unreachable!("expected a node"),
        }
    }

    #[inline]
    pub fn kind(&self) -> SyntaxKind {
        self.0.kind
    }

    /// The source text of the node.
    #[inline]
    pub fn text(&self) -> &'a str {
        self.0.text
    }

    #[inline]
    pub fn parent(&self) -> Option<SyntaxNode<'a>> {
        self.0.parent.get().map(SyntaxNode)
    }

    /// Iterates the node's parent, then its parent and so on.
    pub fn ancestors(&self) -> impl Iterator<Item = SyntaxNode<'a>> + use<'a> {
        std::iter::successors(self.parent(), SyntaxNode::parent)
    }

    /// The index of the node within its parent.
    #[inline]
    pub fn index(&self) -> usize {
        self.0.index.get() as usize
    }

    /// Iterates the child nodes, leaving out the tokens.
    pub fn children(&self) -> impl Iterator<Item = SyntaxNode<'a>> + Clone + use<'a> {
        self.0.children.iter().filter_map(|child| match child {
            Green::Node(node) => Some(SyntaxNode(node)),
            Green::Token(..) => None,
        })
    }

    /// Iterates the child nodes and tokens.
    pub fn children_with_tokens(&self) -> SyntaxElementChildren<'a> {
        SyntaxElementChildren {
            parent: self.0,
            range: 0..self.0.children.len() as u32,
        }
    }

    pub fn first_child(&self) -> Option<SyntaxNode<'a>> {
        self.children().next()
    }

    pub fn last_child(&self) -> Option<SyntaxNode<'a>> {
        self.children().last()
    }

    pub fn first_child_or_token(&self) -> Option<SyntaxElement<'a>> {
        self.child_at(0)
    }

    pub fn last_child_or_token(&self) -> Option<SyntaxElement<'a>> {
        self.0
            .children
            .len()
            .checked_sub(1)
            .and_then(|index| self.child_at(index))
    }

    pub fn next_sibling_or_token(&self) -> Option<SyntaxElement<'a>> {
        self.parent()?.child_at(self.index() + 1)
    }

    pub fn prev_sibling_or_token(&self) -> Option<SyntaxElement<'a>> {
        self.parent()?.child_at(self.index().checked_sub(1)?)
    }

    /// Iterates the node and then its following or preceding siblings, nodes and tokens alike.
    pub fn siblings_with_tokens(&self, direction: Direction) -> SiblingsWithTokens<'a> {
        SiblingsWithTokens::new(SyntaxElement::Node(*self), direction)
    }

    /// The first token within the node, at any depth.
    pub fn first_token(&self) -> Option<SyntaxToken<'a>> {
        self.first_child_or_token()?.first_token()
    }

    /// The last token within the node, at any depth.
    pub fn last_token(&self) -> Option<SyntaxToken<'a>> {
        self.last_child_or_token()?.last_token()
    }

    /// The range of the node's text in the source.
    pub fn text_range(&self) -> std::ops::Range<usize> {
        let start = offset_of(self.parent(), self.index());
        start..start + self.text().len()
    }

    fn child_at(&self, index: usize) -> Option<SyntaxElement<'a>> {
        child_element(self.0, index)
    }
}

impl<'a> SyntaxToken<'a> {
    #[inline]
    fn green(&self) -> (SyntaxKind, &'a str) {
        match self.parent.children[self.index as usize] {
            Green::Token(kind, text) => (kind, text),
            Green::Node(..) => unreachable!("expected a token"),
        }
    }

    #[inline]
    pub fn kind(&self) -> SyntaxKind {
        self.green().0
    }

    /// The source text of the token.
    #[inline]
    pub fn text(&self) -> &'a str {
        self.green().1
    }

    #[inline]
    pub fn parent(&self) -> Option<SyntaxNode<'a>> {
        Some(SyntaxNode(self.parent))
    }

    /// Iterates the token's parent, then its parent and so on.
    pub fn ancestors(&self) -> impl Iterator<Item = SyntaxNode<'a>> + use<'a> {
        std::iter::successors(self.parent(), SyntaxNode::parent)
    }

    /// The index of the token within its parent.
    #[inline]
    pub fn index(&self) -> usize {
        self.index as usize
    }

    pub fn next_sibling_or_token(&self) -> Option<SyntaxElement<'a>> {
        child_element(self.parent, self.index() + 1)
    }

    pub fn prev_sibling_or_token(&self) -> Option<SyntaxElement<'a>> {
        child_element(self.parent, self.index().checked_sub(1)?)
    }

    /// Iterates the token and then its following or preceding siblings, nodes and tokens alike.
    pub fn siblings_with_tokens(&self, direction: Direction) -> SiblingsWithTokens<'a> {
        SiblingsWithTokens::new(SyntaxElement::Token(*self), direction)
    }

    /// The next token in the tree, which isn't necessarily a sibling.
    pub fn next_token(&self) -> Option<SyntaxToken<'a>> {
        match self.next_sibling_or_token() {
            Some(element) => element.first_token(),
            None => self
                .ancestors()
                .find_map(|node| node.next_sibling_or_token())
                .and_then(|element| element.first_token()),
        }
    }

    /// The previous token in the tree, which isn't necessarily a sibling.
    pub fn prev_token(&self) -> Option<SyntaxToken<'a>> {
        match self.prev_sibling_or_token() {
            Some(element) => element.last_token(),
            None => self
                .ancestors()
                .find_map(|node| node.prev_sibling_or_token())
                .and_then(|element| element.last_token()),
        }
    }

    /// The range of the token's text in the source.
    pub fn text_range(&self) -> std::ops::Range<usize> {
        let start = offset_of(self.parent(), self.index());
        start..start + self.text().len()
    }
}

impl<'a> SyntaxElement<'a> {
    pub fn kind(&self) -> SyntaxKind {
        match self {
            SyntaxElement::Node(node) => node.kind(),
            SyntaxElement::Token(token) => token.kind(),
        }
    }

    /// The source text of the node or token.
    pub fn text(&self) -> &'a str {
        match self {
            SyntaxElement::Node(node) => node.text(),
            SyntaxElement::Token(token) => token.text(),
        }
    }

    pub fn index(&self) -> usize {
        match self {
            SyntaxElement::Node(node) => node.index(),
            SyntaxElement::Token(token) => token.index(),
        }
    }

    pub fn parent(&self) -> Option<SyntaxNode<'a>> {
        match self {
            SyntaxElement::Node(node) => node.parent(),
            SyntaxElement::Token(token) => token.parent(),
        }
    }

    pub fn into_node(self) -> Option<SyntaxNode<'a>> {
        match self {
            SyntaxElement::Node(node) => Some(node),
            SyntaxElement::Token(_) => None,
        }
    }

    pub fn into_token(self) -> Option<SyntaxToken<'a>> {
        match self {
            SyntaxElement::Node(_) => None,
            SyntaxElement::Token(token) => Some(token),
        }
    }

    pub fn as_node(&self) -> Option<&SyntaxNode<'a>> {
        match self {
            SyntaxElement::Node(node) => Some(node),
            SyntaxElement::Token(_) => None,
        }
    }

    pub fn as_token(&self) -> Option<&SyntaxToken<'a>> {
        match self {
            SyntaxElement::Node(_) => None,
            SyntaxElement::Token(token) => Some(token),
        }
    }

    pub fn next_sibling_or_token(&self) -> Option<SyntaxElement<'a>> {
        match self {
            SyntaxElement::Node(node) => node.next_sibling_or_token(),
            SyntaxElement::Token(token) => token.next_sibling_or_token(),
        }
    }

    pub fn prev_sibling_or_token(&self) -> Option<SyntaxElement<'a>> {
        match self {
            SyntaxElement::Node(node) => node.prev_sibling_or_token(),
            SyntaxElement::Token(token) => token.prev_sibling_or_token(),
        }
    }

    pub fn first_token(&self) -> Option<SyntaxToken<'a>> {
        match self {
            SyntaxElement::Node(node) => node.first_token(),
            SyntaxElement::Token(token) => Some(*token),
        }
    }

    pub fn last_token(&self) -> Option<SyntaxToken<'a>> {
        match self {
            SyntaxElement::Node(node) => node.last_token(),
            SyntaxElement::Token(token) => Some(*token),
        }
    }

    pub fn text_range(&self) -> std::ops::Range<usize> {
        match self {
            SyntaxElement::Node(node) => node.text_range(),
            SyntaxElement::Token(token) => token.text_range(),
        }
    }
}

/// Iterator of the child nodes and tokens of a node.
#[derive(Clone)]
pub struct SyntaxElementChildren<'a> {
    parent: &'a NodeData<'a>,
    range: std::ops::Range<u32>,
}

impl<'a> Iterator for SyntaxElementChildren<'a> {
    type Item = SyntaxElement<'a>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let index = self.range.next()?;
        child_element(self.parent, index as usize)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.range.size_hint()
    }
}

impl DoubleEndedIterator for SyntaxElementChildren<'_> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        let index = self.range.next_back()?;
        child_element(self.parent, index as usize)
    }
}

impl ExactSizeIterator for SyntaxElementChildren<'_> {}

/// Iterator of a node or token and then its following or preceding siblings.
#[derive(Clone)]
pub struct SiblingsWithTokens<'a> {
    next: Option<SyntaxElement<'a>>,
    direction: Direction,
}

impl<'a> SiblingsWithTokens<'a> {
    fn new(start: SyntaxElement<'a>, direction: Direction) -> Self {
        Self {
            next: Some(start),
            direction,
        }
    }
}

impl<'a> Iterator for SiblingsWithTokens<'a> {
    type Item = SyntaxElement<'a>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let current = self.next?;
        self.next = match self.direction {
            Direction::Next => current.next_sibling_or_token(),
            Direction::Prev => current.prev_sibling_or_token(),
        };
        Some(current)
    }
}

/// Iterator of the child nodes of a node that are of one AST type.
pub struct AstChildren<'a, N> {
    children: SyntaxElementChildren<'a>,
    _node: PhantomData<N>,
}

impl<'a, N: AstNode<'a>> Iterator for AstChildren<'a, N> {
    type Item = N;

    fn next(&mut self) -> Option<N> {
        self.children
            .by_ref()
            .find_map(|child| child.into_node().and_then(N::cast))
    }
}

/// A typed node of the tree, which wraps a [`SyntaxNode`] of the matching kind.
pub trait AstNode<'a>: Sized {
    fn can_cast(kind: SyntaxKind) -> bool;
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self>;
    fn syntax(&self) -> SyntaxNode<'a>;
}

/// Helpers for implementing the AST nodes.
pub mod support {
    use super::*;

    pub fn child<'a, N: AstNode<'a>>(parent: &SyntaxNode<'a>) -> Option<N> {
        parent.children().find_map(N::cast)
    }

    pub fn children<'a, N: AstNode<'a>>(parent: &SyntaxNode<'a>) -> AstChildren<'a, N> {
        AstChildren {
            children: parent.children_with_tokens(),
            _node: PhantomData,
        }
    }

    pub fn token<'a>(parent: &SyntaxNode<'a>, kind: SyntaxKind) -> Option<SyntaxToken<'a>> {
        parent
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }
}

impl PartialEq for SyntaxNode<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}
impl Eq for SyntaxNode<'_> {}
impl Hash for SyntaxNode<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::ptr::hash(self.0, state);
    }
}

impl PartialEq for SyntaxToken<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.parent, other.parent) && self.index == other.index
    }
}
impl Eq for SyntaxToken<'_> {}
impl Hash for SyntaxToken<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::ptr::hash(self.parent, state);
        self.index.hash(state);
    }
}

impl fmt::Display for SyntaxNode<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text())
    }
}

impl fmt::Display for SyntaxToken<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text())
    }
}

impl fmt::Display for SyntaxElement<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text())
    }
}

/// Like rowan's: `{:?}` writes the kind and range, and `{:#?}` writes the whole tree.
impl fmt::Debug for SyntaxNode<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            write_tree(f, SyntaxElement::Node(*self), 0)
        } else {
            let range = self.text_range();
            write!(f, "{:?}@{}..{}", self.kind(), range.start, range.end)
        }
    }
}

impl fmt::Debug for SyntaxToken<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let range = self.text_range();
        write!(f, "{:?}@{}..{}", self.kind(), range.start, range.end)?;
        let text = self.text();
        if text.len() < 25 {
            return write!(f, " {text:?}");
        }
        for index in 21..25 {
            if text.is_char_boundary(index) {
                let text = format!("{} ...", &text[..index]);
                return write!(f, " {text:?}");
            }
        }
        unreachable!()
    }
}

impl fmt::Debug for SyntaxElement<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SyntaxElement::Node(node) => fmt::Debug::fmt(node, f),
            SyntaxElement::Token(token) => fmt::Debug::fmt(token, f),
        }
    }
}

fn write_tree(f: &mut fmt::Formatter<'_>, element: SyntaxElement<'_>, level: usize) -> fmt::Result {
    for _ in 0..level {
        f.write_str("  ")?;
    }
    match element {
        SyntaxElement::Node(node) => {
            writeln!(f, "{node:?}")?;
            for child in node.children_with_tokens() {
                write_tree(f, child, level + 1)?;
            }
        }
        SyntaxElement::Token(token) => writeln!(f, "{token:?}")?,
    }
    Ok(())
}

/// The data of a node, which its [`SyntaxNode`] refers to.
pub(crate) struct NodeData<'a> {
    kind: SyntaxKind,
    /// The index of the node within its parent.
    index: Cell<u32>,
    parent: Cell<Option<&'a NodeData<'a>>>,
    text: &'a str,
    children: &'a [Green<'a>],
}

/// A child of a node, as the parser builds it.
#[derive(Clone, Copy)]
pub(crate) enum Green<'a> {
    Node(&'a NodeData<'a>),
    Token(SyntaxKind, &'a str),
}

impl<'a> Green<'a> {
    fn text(&self) -> &'a str {
        match self {
            Green::Node(node) => node.text,
            Green::Token(_, text) => text,
        }
    }
}

/// Creates a node from its children, whose texts are consecutive slices of `source`.
pub(crate) fn new_node<'a>(
    arena: &'a bumpalo::Bump,
    source: &'a str,
    kind: SyntaxKind,
    children: &'a [Green<'a>],
) -> Green<'a> {
    let text = match (children.first(), children.last()) {
        (Some(first), Some(last)) => {
            let base = source.as_ptr() as usize;
            let start = first.text().as_ptr() as usize - base;
            let last = last.text();
            let end = last.as_ptr() as usize - base + last.len();
            &source[start..end]
        }
        _ => &source[..0],
    };
    let node = arena.alloc(NodeData {
        kind,
        index: Cell::new(0),
        parent: Cell::new(None),
        text,
        children,
    });
    for (index, child) in children.iter().enumerate() {
        if let Green::Node(child) = child {
            child.parent.set(Some(node));
            child.index.set(index as u32);
        }
    }
    Green::Node(node)
}

fn child_element<'a>(parent: &'a NodeData<'a>, index: usize) -> Option<SyntaxElement<'a>> {
    Some(match parent.children.get(index)? {
        Green::Node(node) => SyntaxElement::Node(SyntaxNode(node)),
        Green::Token(..) => SyntaxElement::Token(SyntaxToken {
            parent,
            index: index as u32,
        }),
    })
}

/// The offset in the source of the child at `index` of `parent`.
fn offset_of(parent: Option<SyntaxNode<'_>>, index: usize) -> usize {
    match parent {
        Some(parent) => {
            let start = offset_of(parent.parent(), parent.index());
            start
                + parent.0.children[..index]
                    .iter()
                    .map(|child| child.text().len())
                    .sum::<usize>()
        }
        None => 0,
    }
}
