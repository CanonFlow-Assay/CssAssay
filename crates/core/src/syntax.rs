use cssparser::{
    AtRuleParser, BasicParseErrorKind, CowRcStr, DeclarationParser, ParseError, ParseErrorKind,
    Parser, ParserState, QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, SourceLocation,
    StyleSheetParser, Token, parse_important,
};

use crate::Location;

const MAX_DEPTH: u8 = 48;

pub(super) struct Declaration<'a> {
    pub name: String,
    pub value: &'a str,
    pub important: bool,
    pub location: Location,
}

pub(super) enum Item<'a> {
    Declaration(Declaration<'a>),
    Style {
        selector: &'a str,
        children: Vec<Item<'a>>,
        location: Location,
    },
    At {
        name: String,
        prelude: &'a str,
        children: Option<Vec<Item<'a>>>,
        location: Location,
    },
    Invalid {
        input: &'a str,
        location: Location,
    },
}

pub(super) struct StructureIssue {
    pub location: Location,
    pub message: &'static str,
    pub incomplete: bool,
}

pub(super) fn structure(css: &str) -> Result<(), StructureIssue> {
    let mut parser = Parser::new(css);
    parser.set_nested_block_limit(MAX_DEPTH);
    validate_components(&mut parser).map_err(|error| {
        let (message, incomplete) = match error.kind {
            ParseErrorKind::Custom(issue) => return issue,
            ParseErrorKind::Basic(BasicParseErrorKind::TooManyNestedBlocks) => {
                ("The stylesheet exceeds the nesting limit.", true)
            }
            ParseErrorKind::Basic(_) => ("A CSS token or delimiter is invalid.", false),
        };
        StructureIssue {
            location: location(parser.current_source_location()),
            message,
            incomplete,
        }
    })
}

fn validate_components(input: &mut Parser<'_>) -> Result<(), ParseError<StructureIssue>> {
    loop {
        let start = input.state();
        let Ok(token) = input.next_including_whitespace_and_comments().cloned() else {
            break;
        };
        let issue = |message| {
            ParseError::custom(StructureIssue {
                location: location(start.source_location()),
                message,
                incomplete: false,
            })
        };
        match token {
            Token::Function(_)
            | Token::ParenthesisBlock
            | Token::SquareBracketBlock
            | Token::CurlyBracketBlock => {
                let inside_end = input.parse_nested_block(|nested| {
                    validate_components(nested)?;
                    Ok(nested.position())
                })?;
                if inside_end == input.position() {
                    return Err(issue("Close this CSS block or function."));
                }
            }
            Token::Comment(_) => {
                let raw = input.slice_from(start.position());
                if raw.len() < 4 || !raw.ends_with("*/") {
                    return Err(issue("Close this CSS comment."));
                }
            }
            Token::QuotedString(_) => {
                let raw = input.slice_from(start.position());
                let escaping = raw
                    .bytes()
                    .rev()
                    .skip(1)
                    .take_while(|byte| *byte == b'\\')
                    .count();
                if raw.len() < 2
                    || raw.as_bytes().first() != raw.as_bytes().last()
                    || escaping % 2 != 0
                {
                    return Err(issue("Close this CSS string."));
                }
            }
            Token::UnquotedUrl(_) if !input.slice_from(start.position()).ends_with(')') => {
                return Err(issue("Close this CSS URL."));
            }
            token if token.is_parse_error() => {
                return Err(issue("A CSS token or delimiter is invalid."));
            }
            _ => {}
        }
    }
    Ok(())
}

pub(super) fn stylesheet(css: &str) -> Vec<Item<'_>> {
    let mut parser = Parser::new(css);
    StyleSheetParser::new(
        &mut parser,
        &mut AstParser {
            declarations: false,
            depth: 0,
        },
    )
    .map(keep_error)
    .collect()
}

fn keep_error<'a>(result: Result<Item<'a>, (ParseError<()>, &'a str, SourceLocation)>) -> Item<'a> {
    result.unwrap_or_else(|(_, input, place)| Item::Invalid {
        input,
        location: location(place),
    })
}

struct AstParser {
    declarations: bool,
    depth: u8,
}

impl AstParser {
    fn body<'a>(
        &self,
        input: &mut Parser<'a>,
        declarations: bool,
    ) -> Result<Vec<Item<'a>>, ParseError<()>> {
        if self.depth >= MAX_DEPTH {
            return Err(ParseError::from_basic_kind(
                BasicParseErrorKind::TooManyNestedBlocks,
            ));
        }
        let mut child = AstParser {
            declarations,
            depth: self.depth + 1,
        };
        Ok(RuleBodyParser::new(input, &mut child)
            .map(keep_error)
            .collect())
    }
}

impl<'a> RuleBodyItemParser<'a, Item<'a>, ()> for AstParser {
    fn parse_declarations(&self) -> bool {
        self.declarations
    }

    fn parse_qualified(&self) -> bool {
        true
    }
}

impl<'a> DeclarationParser<'a> for AstParser {
    type Declaration = Item<'a>;
    type Error = ();

    fn parse_value(
        &mut self,
        name: CowRcStr<'a>,
        input: &mut Parser<'a>,
        start: &ParserState,
    ) -> Result<Self::Declaration, ParseError<Self::Error>> {
        let source = input.position();
        loop {
            let end = input.position();
            if input
                .try_parse(|parser| {
                    parse_important(parser)?;
                    parser.expect_exhausted()
                })
                .is_ok()
            {
                return Ok(Item::Declaration(Declaration {
                    name: name.to_string(),
                    value: input.slice(source..end).trim(),
                    important: true,
                    location: location(start.source_location()),
                }));
            }
            let Ok(token) = input.next() else { break };
            if matches!(
                token,
                Token::Function(_)
                    | Token::ParenthesisBlock
                    | Token::SquareBracketBlock
                    | Token::CurlyBracketBlock
            ) {
                input.parse_nested_block(|nested| {
                    remainder(nested);
                    Ok::<_, ParseError<()>>(())
                })?;
            }
        }
        Ok(Item::Declaration(Declaration {
            name: name.to_string(),
            value: input.slice_from(source).trim(),
            important: false,
            location: location(start.source_location()),
        }))
    }
}

impl<'a> QualifiedRuleParser<'a> for AstParser {
    type Prelude = &'a str;
    type QualifiedRule = Item<'a>;
    type Error = ();

    fn parse_prelude(
        &mut self,
        input: &mut Parser<'a>,
    ) -> Result<Self::Prelude, ParseError<Self::Error>> {
        Ok(remainder(input))
    }

    fn parse_block(
        &mut self,
        selector: Self::Prelude,
        start: &ParserState,
        input: &mut Parser<'a>,
    ) -> Result<Self::QualifiedRule, ParseError<Self::Error>> {
        if selector.is_empty() {
            return Err(ParseError::from_basic_kind(
                BasicParseErrorKind::QualifiedRuleInvalid,
            ));
        }
        Ok(Item::Style {
            selector,
            children: self.body(input, true)?,
            location: location(start.source_location()),
        })
    }
}

impl<'a> AtRuleParser<'a> for AstParser {
    type Prelude = (String, &'a str);
    type AtRule = Item<'a>;
    type Error = ();

    fn parse_prelude(
        &mut self,
        name: CowRcStr<'a>,
        input: &mut Parser<'a>,
    ) -> Result<Self::Prelude, ParseError<Self::Error>> {
        Ok((name.to_ascii_lowercase(), remainder(input)))
    }

    fn rule_without_block(
        &mut self,
        (name, prelude): Self::Prelude,
        start: &ParserState,
    ) -> Result<Self::AtRule, ()> {
        Ok(Item::At {
            name,
            prelude,
            children: None,
            location: location(start.source_location()),
        })
    }

    fn parse_block(
        &mut self,
        (name, prelude): Self::Prelude,
        start: &ParserState,
        input: &mut Parser<'a>,
    ) -> Result<Self::AtRule, ParseError<Self::Error>> {
        let permits_declarations = !matches!(
            name.as_str(),
            "layer"
                | "media"
                | "supports"
                | "scope"
                | "container"
                | "starting-style"
                | "keyframes"
                | "-webkit-keyframes"
        );
        let children = self.body(input, self.declarations || permits_declarations)?;
        Ok(Item::At {
            name,
            prelude,
            children: Some(children),
            location: location(start.source_location()),
        })
    }
}

fn remainder<'a>(input: &mut Parser<'a>) -> &'a str {
    let start = input.position();
    while input.next().is_ok() {}
    input.slice_from(start).trim()
}

pub(super) fn supports_test(prelude: &str) -> Option<(String, &str)> {
    let mut parser = Parser::new(prelude);
    parser
        .parse_entirely(|input| {
            input.expect_parenthesis_block()?;
            input.parse_nested_block(|input| {
                let name = input.expect_ident()?.to_ascii_lowercase();
                input.expect_colon()?;
                Ok::<_, ParseError<()>>((name, remainder(input)))
            })
        })
        .ok()
}

pub(super) fn direct_tokens(input: &str) -> Vec<Token<'_>> {
    let mut parser = Parser::new(input);
    let mut tokens = Vec::new();
    while let Ok(token) = parser.next() {
        tokens.push(token.clone());
    }
    tokens
}

pub(super) fn visit_tokens(css: &str, mut visit: impl FnMut(&Token<'_>)) {
    fn visit_block<'a>(
        input: &mut Parser<'a>,
        visit: &mut impl FnMut(&Token<'a>),
    ) -> Result<(), ParseError<()>> {
        while let Ok(token) = input.next().cloned() {
            visit(&token);
            if matches!(
                token,
                Token::Function(_)
                    | Token::ParenthesisBlock
                    | Token::CurlyBracketBlock
                    | Token::SquareBracketBlock
            ) {
                input.parse_nested_block(|nested| visit_block(nested, visit))?;
            }
        }
        Ok(())
    }

    let mut parser = Parser::new(css);
    let _ = visit_block(&mut parser, &mut visit);
}

pub(super) fn is_star_hack(rejected: &str) -> bool {
    let mut parser = Parser::new(rejected);
    parser.expect_delim('*').is_ok()
        && parser.expect_ident().is_ok()
        && parser.expect_colon().is_ok()
}

pub(super) fn location(location: SourceLocation) -> Location {
    Location {
        line: location.line.saturating_add(1),
        column: location.column,
    }
}
