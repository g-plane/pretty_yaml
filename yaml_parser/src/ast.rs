//! Abstract Syntax Tree, layered on top of untyped `SyntaxNode`s.

use super::{SyntaxKind, SyntaxNode, SyntaxToken};
use crate::tree::{
    AstChildren, AstNode,
    support::{child, children, token},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `&anchor` and/or `!!tag`.
pub struct Properties<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> Properties<'a> {
    pub fn anchor_property(&self) -> Option<AnchorProperty<'a>> {
        child(&self.syntax)
    }
    pub fn tag_property(&self) -> Option<TagProperty<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for Properties<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::PROPERTIES
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Properties { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `!<...>`, `!!xxx`, or `!`.
pub struct TagProperty<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> TagProperty<'a> {
    pub fn verbatim_tag(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::VERBATIM_TAG)
    }
    pub fn shorthand_tag(&self) -> Option<ShorthandTag<'a>> {
        child(&self.syntax)
    }
    pub fn non_specific_tag(&self) -> Option<NonSpecificTag<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for TagProperty<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::TAG_PROPERTY
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(TagProperty { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `!xxx`, `!!`, or `!`.
pub struct TagHandle<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> TagHandle<'a> {
    pub fn primary(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::TAG_HANDLE_PRIMARY)
    }
    pub fn secondary(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::TAG_HANDLE_SECONDARY)
    }
    pub fn named(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::TAG_HANDLE_NAMED)
    }
}
impl<'a> AstNode<'a> for TagHandle<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::TAG_HANDLE
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(TagHandle { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `!!xxx`.
pub struct ShorthandTag<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> ShorthandTag<'a> {
    pub fn tag_handle(&self) -> Option<TagHandle<'a>> {
        child(&self.syntax)
    }
    pub fn tag_char(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::TAG_CHAR)
    }
}
impl<'a> AstNode<'a> for ShorthandTag<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::SHORTHAND_TAG
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(ShorthandTag { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `!`.
pub struct NonSpecificTag<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> NonSpecificTag<'a> {
    pub fn exclamation_mark(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::EXCLAMATION_MARK)
    }
}
impl<'a> AstNode<'a> for NonSpecificTag<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::NON_SPECIFIC_TAG
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(NonSpecificTag { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `&anchor`.
pub struct AnchorProperty<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> AnchorProperty<'a> {
    pub fn ampersand(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::AMPERSAND)
    }
    pub fn anchor_name(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::ANCHOR_NAME)
    }
}
impl<'a> AstNode<'a> for AnchorProperty<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::ANCHOR_PROPERTY
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(AnchorProperty { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `*anchor`.
pub struct Alias<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> Alias<'a> {
    pub fn asterisk(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::ASTERISK)
    }
    pub fn anchor_name(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::ANCHOR_NAME)
    }
}
impl<'a> AstNode<'a> for Alias<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::ALIAS
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Alias { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `[1, 2]`.
pub struct FlowSeq<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> FlowSeq<'a> {
    pub fn l_bracket(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::L_BRACKET)
    }
    pub fn entries(&self) -> Option<FlowSeqEntries<'a>> {
        child(&self.syntax)
    }
    pub fn r_bracket(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::R_BRACKET)
    }
}
impl<'a> AstNode<'a> for FlowSeq<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::FLOW_SEQ
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(FlowSeq { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `1, 2` in `[1, 2]` (without brackets).
pub struct FlowSeqEntries<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> FlowSeqEntries<'a> {
    pub fn entries(&self) -> AstChildren<'a, FlowSeqEntry<'a>> {
        children(&self.syntax)
    }
}
impl<'a> AstNode<'a> for FlowSeqEntries<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::FLOW_SEQ_ENTRIES
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(FlowSeqEntries { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for each item in `[1, 2]` (without comma).
pub struct FlowSeqEntry<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> FlowSeqEntry<'a> {
    pub fn flow(&self) -> Option<Flow<'a>> {
        child(&self.syntax)
    }
    pub fn flow_pair(&self) -> Option<FlowPair<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for FlowSeqEntry<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::FLOW_SEQ_ENTRY
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(FlowSeqEntry { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `{a: 1, b: 2}`.
pub struct FlowMap<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> FlowMap<'a> {
    pub fn l_brace(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::L_BRACE)
    }
    pub fn entries(&self) -> Option<FlowMapEntries<'a>> {
        child(&self.syntax)
    }
    pub fn r_brace(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::R_BRACE)
    }
}
impl<'a> AstNode<'a> for FlowMap<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::FLOW_MAP
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(FlowMap { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `a: 1, b: 2` in `{a: 1, b: 2}` (without braces).
pub struct FlowMapEntries<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> FlowMapEntries<'a> {
    pub fn entries(&self) -> AstChildren<'a, FlowMapEntry<'a>> {
        children(&self.syntax)
    }
}
impl<'a> AstNode<'a> for FlowMapEntries<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::FLOW_MAP_ENTRIES
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(FlowMapEntries { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for each item (like `a: 1`) in `{a: 1, b: 2}` (without comma).
pub struct FlowMapEntry<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> FlowMapEntry<'a> {
    pub fn key(&self) -> Option<FlowMapKey<'a>> {
        child(&self.syntax)
    }
    pub fn colon(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::COLON)
    }
    pub fn value(&self) -> Option<FlowMapValue<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for FlowMapEntry<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::FLOW_MAP_ENTRY
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(FlowMapEntry { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `a` or `b` in `{a: 1, b: 2}`.
pub struct FlowMapKey<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> FlowMapKey<'a> {
    pub fn question_mark(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::QUESTION_MARK)
    }
    pub fn flow(&self) -> Option<Flow<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for FlowMapKey<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::FLOW_MAP_KEY
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(FlowMapKey { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `1` or `2` in `{a: 1, b: 2}`.
pub struct FlowMapValue<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> FlowMapValue<'a> {
    pub fn flow(&self) -> Option<Flow<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for FlowMapValue<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::FLOW_MAP_VALUE
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(FlowMapValue { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `a: 1` in `[a: 1]`.
pub struct FlowPair<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> FlowPair<'a> {
    pub fn key(&self) -> Option<FlowMapKey<'a>> {
        child(&self.syntax)
    }
    pub fn colon(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::COLON)
    }
    pub fn value(&self) -> Option<FlowMapValue<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for FlowPair<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::FLOW_PAIR
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(FlowPair { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `""`, `''`, `plain`, `[]` or `{}`.
pub struct Flow<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> Flow<'a> {
    pub fn properties(&self) -> Option<Properties<'a>> {
        child(&self.syntax)
    }
    pub fn double_qouted_scalar(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::DOUBLE_QUOTED_SCALAR)
    }
    pub fn single_quoted_scalar(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::SINGLE_QUOTED_SCALAR)
    }
    pub fn plain_scalar(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::PLAIN_SCALAR)
    }
    pub fn flow_seq(&self) -> Option<FlowSeq<'a>> {
        child(&self.syntax)
    }
    pub fn flow_map(&self) -> Option<FlowMap<'a>> {
        child(&self.syntax)
    }
    pub fn alias(&self) -> Option<Alias<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for Flow<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::FLOW
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Flow { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `+` or `-` in block scalar.
/// ```yaml
/// |+
///   ...
/// >-
///   ...
/// ```
pub struct ChompingIndicator<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> ChompingIndicator<'a> {
    pub fn plus(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::PLUS)
    }
    pub fn minus(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::MINUS)
    }
}
impl<'a> AstNode<'a> for ChompingIndicator<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::CHOMPING_INDICATOR
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(ChompingIndicator { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for multi-line text that starts with `|` or `>`.
/// ```yaml
/// |+
///   ...
/// >-
///   ...
/// ```
pub struct BlockScalar<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> BlockScalar<'a> {
    pub fn bar(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::BAR)
    }
    pub fn greater_than(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::GREATER_THAN)
    }
    pub fn indent_indicator(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::INDENT_INDICATOR)
    }
    pub fn chomping_indicator(&self) -> Option<ChompingIndicator<'a>> {
        child(&self.syntax)
    }
    pub fn text(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::BLOCK_SCALAR_TEXT)
    }
}
impl<'a> AstNode<'a> for BlockScalar<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::BLOCK_SCALAR
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(BlockScalar { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for sequence that contains one or more `- item`.
/// ```yaml
/// - item1
/// - item2
/// ```
pub struct BlockSeq<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> BlockSeq<'a> {
    pub fn entries(&self) -> AstChildren<'a, BlockSeqEntry<'a>> {
        children(&self.syntax)
    }
}
impl<'a> AstNode<'a> for BlockSeq<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::BLOCK_SEQ
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(BlockSeq { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for each item like `- item1` in block sequence.
pub struct BlockSeqEntry<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> BlockSeqEntry<'a> {
    pub fn minus(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::MINUS)
    }
    pub fn block(&self) -> Option<Block<'a>> {
        child(&self.syntax)
    }
    pub fn flow(&self) -> Option<Flow<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for BlockSeqEntry<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::BLOCK_SEQ_ENTRY
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(BlockSeqEntry { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for key-value pairs object.
/// ```yaml
/// key1: value1
/// key2: value2
/// ```
pub struct BlockMap<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> BlockMap<'a> {
    pub fn entries(&self) -> AstChildren<'a, BlockMapEntry<'a>> {
        children(&self.syntax)
    }
}
impl<'a> AstNode<'a> for BlockMap<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::BLOCK_MAP
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(BlockMap { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for each key-value pair like `key1: value1` in block map.
pub struct BlockMapEntry<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> BlockMapEntry<'a> {
    pub fn key(&self) -> Option<BlockMapKey<'a>> {
        child(&self.syntax)
    }
    pub fn colon(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::COLON)
    }
    pub fn value(&self) -> Option<BlockMapValue<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for BlockMapEntry<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::BLOCK_MAP_ENTRY
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(BlockMapEntry { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `key1` in `key1: value1`.
pub struct BlockMapKey<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> BlockMapKey<'a> {
    pub fn question_mark(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::QUESTION_MARK)
    }
    pub fn block(&self) -> Option<Block<'a>> {
        child(&self.syntax)
    }
    pub fn flow(&self) -> Option<Flow<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for BlockMapKey<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::BLOCK_MAP_KEY
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(BlockMapKey { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `value1` in `key1: value1`.
pub struct BlockMapValue<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> BlockMapValue<'a> {
    pub fn block(&self) -> Option<Block<'a>> {
        child(&self.syntax)
    }
    pub fn flow(&self) -> Option<Flow<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for BlockMapValue<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::BLOCK_MAP_VALUE
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(BlockMapValue { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for block scalar, block sequence or block map.
pub struct Block<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> Block<'a> {
    pub fn properties(&self) -> Option<Properties<'a>> {
        child(&self.syntax)
    }
    pub fn block_scalar(&self) -> Option<BlockScalar<'a>> {
        child(&self.syntax)
    }
    pub fn block_seq(&self) -> Option<BlockSeq<'a>> {
        child(&self.syntax)
    }
    pub fn block_map(&self) -> Option<BlockMap<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for Block<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::BLOCK
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Block { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `%YAML 1.2`.
pub struct YamlDirective<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> YamlDirective<'a> {
    pub fn directive_name(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::DIRECTIVE_NAME)
    }
    pub fn yaml_version(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::YAML_VERSION)
    }
}
impl<'a> AstNode<'a> for YamlDirective<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::YAML_DIRECTIVE
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(YamlDirective { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `%TAG ! tag:yaml.org,2002:`.
pub struct TagDirective<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> TagDirective<'a> {
    pub fn directive_name(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::DIRECTIVE_NAME)
    }
    pub fn tag_handle(&self) -> Option<TagHandle<'a>> {
        child(&self.syntax)
    }
    pub fn tag_prefix(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::TAG_PREFIX)
    }
}
impl<'a> AstNode<'a> for TagDirective<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::TAG_DIRECTIVE
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(TagDirective { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `%unknown ...`.
pub struct ReservedDirective<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> ReservedDirective<'a> {
    pub fn directive_name(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::DIRECTIVE_NAME)
    }
    pub fn directive_param(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::DIRECTIVE_PARAM)
    }
}
impl<'a> AstNode<'a> for ReservedDirective<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::RESERVED_DIRECTIVE
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(ReservedDirective { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for `%YAML 1.2`, `%TAG ! tag:yaml.org,2002:`, or `%unknown ...`.
pub struct Directive<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> Directive<'a> {
    pub fn percent(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::PERCENT)
    }
    pub fn yaml_directive(&self) -> Option<YamlDirective<'a>> {
        child(&self.syntax)
    }
    pub fn tag_directive(&self) -> Option<TagDirective<'a>> {
        child(&self.syntax)
    }
    pub fn reserved_directive(&self) -> Option<ReservedDirective<'a>> {
        child(&self.syntax)
    }
}
impl<'a> AstNode<'a> for Directive<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::DIRECTIVE
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Directive { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Syntax for a whole document which can contain directives, block/flow.
pub struct Document<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> Document<'a> {
    pub fn directives(&self) -> AstChildren<'a, Directive<'a>> {
        children(&self.syntax)
    }
    pub fn directives_end(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::DIRECTIVES_END)
    }
    pub fn block(&self) -> Option<Block<'a>> {
        child(&self.syntax)
    }
    pub fn flow(&self) -> Option<Flow<'a>> {
        child(&self.syntax)
    }
    pub fn document_end(&self) -> Option<SyntaxToken<'a>> {
        token(&self.syntax, SyntaxKind::DOCUMENT_END)
    }
}
impl<'a> AstNode<'a> for Document<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::DOCUMENT
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Document { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Root contains zero or more documents.
pub struct Root<'a> {
    syntax: SyntaxNode<'a>,
}
impl<'a> Root<'a> {
    pub fn documents(&self) -> AstChildren<'a, Document<'a>> {
        children(&self.syntax)
    }
}
impl<'a> AstNode<'a> for Root<'a> {
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::ROOT
    }
    fn cast(syntax: SyntaxNode<'a>) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Root { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> SyntaxNode<'a> {
        self.syntax
    }
}
