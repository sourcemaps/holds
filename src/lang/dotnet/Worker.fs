/// Asks the F# compiler where the functions, comments and names of each file stand, and compiles them. One request is a line with the name of a file:
/// it has the arguments of the compiler in it, with a zero between them. The answer is two lines of JSON: what's in the files, and what the compiler says.
/// Before that, it can ask itself which files it can open, and gets one line back. An empty line has no answer: the compiler forgets what it has read of libraries
/// then, since it only looks at their names and times.
module Worker
#nowarn "57"
open System
open System.IO
open System.Text
open System.Reflection.Metadata
open System.Reflection.PortableExecutable
open FSharp.Compiler.CodeAnalysis
open FSharp.Compiler.Diagnostics
open FSharp.Compiler.IO
open FSharp.Compiler.Syntax
open FSharp.Compiler.SyntaxTrivia
open FSharp.Compiler.Text
open FSharp.Compiler.Tokenization

type Json = Text of string | Number of int | Yes of bool | List of Json list | Nothing | Object of (string * Json) list

let rec write (out: StringBuilder) one =
    let all (first: char) items (last: char) each =
        out.Append first |> ignore
        items |> List.iteri (fun at item -> (if at > 0 then out.Append ',' |> ignore); each item)
        out.Append last |> ignore
    match one with
    | Text text ->
        out.Append '"' |> ignore
        for sign in text do
            if sign = '"' || sign = '\\' then out.Append('\\').Append sign |> ignore
            elif sign < ' ' || Char.IsSurrogate sign || sign = '\u2028' then out.Append("\\u").Append((int sign).ToString "x4") |> ignore
            else out.Append sign |> ignore
        out.Append '"' |> ignore
    | Number number -> out.Append number |> ignore
    | Yes yes -> out.Append(if yes then "true" else "false") |> ignore
    | Nothing -> out.Append "null" |> ignore
    | List items -> all '[' items ']' (write out)
    | Object items -> all '{' items '}' (fun (name, item) -> write out (Text name); out.Append ':' |> ignore; write out item)

let place (one: pos) = List [ Number one.Line; Number one.Column ]
let earliest (all: pos list) = all |> List.reduce (fun a b -> if Position.posLt b a then b else a)

/// What the compiler calls it, and how a person does.
type Name = { Shown: string; Compiled: string list }

/// `(+)`. Points and colons stand between names, so an operator with one of them goes by its compiled name.
let shownSign (sign: string) = if sign.Contains '.' || sign.Contains ':' then PrettyNaming.CompileOpName sign else "(" + sign + ")"

let nameOf (one: Ident) =
    let name = PrettyNaming.ConvertValLogicalNameToDisplayNameCore one.idText
    let isWord = PrettyNaming.IsIdentifierName name || one.idText = name && not (name.StartsWith "|")
    { Shown = (if isWord then name else shownSign name); Compiled = [ one.idText ] }

let rec isUnit one =
    match one with
    | SynType.LongIdent(SynLongIdent(id = [ one ])) -> one.idText = "unit"
    | SynType.Paren(innerType = inner) -> isUnit inner
    | _ -> false

/// The name of an input, if it's nothing but a name.
let rec inputName one =
    match one with
    | SynPat.Named(ident = SynIdent(ident = name)) | SynPat.OptionalVal(ident = name) -> Text name.idText
    | SynPat.Typed(pat = inner) | SynPat.Attrib(pat = inner) | SynPat.Paren(pat = inner) -> inputName inner
    | _ -> Nothing

/// Each input of a group such as `(a: int, b)`: its name, from where to where it goes, and whether a comma follows.
let rec inputs one =
    let shown (one: SynPat) (till: pos) hasMore = List [ inputName one; place one.Range.Start; place till; Yes hasMore ]
    match one with
    | SynPat.Paren(pat = SynPat.Const(constant = SynConst.Unit)) | SynPat.Const(constant = SynConst.Unit) -> []
    | SynPat.Paren(pat = SynPat.Tuple(isStruct = false; elementPats = all; commaRanges = commas); range = whole) ->
        let ends = (commas |> List.map _.Start) @ [ whole.End ]
        all |> List.mapi (fun at one -> shown one ends.[at] (at + 1 < all.Length))
    | other -> [ shown other other.Range.End false ]

let isTest = set [ "Fact"; "Theory"; "Test"; "TestCase"; "TestCaseSource"; "TestMethod"; "DataTestMethod"; "Property" ]

let attributes (all: SynAttributeList list) =
    [ for list in all do
        for one in list.Attributes do
            let (SynLongIdent(id = path)) = one.TypeName
            let name = (List.last path).idText
            yield (if name.EndsWith "Attribute" then name.Substring(0, name.Length - 9) else name), one.ArgExpr ]

type Found() =
    let found = ResizeArray<Json>()
    let names = Collections.Generic.HashSet<struct (int * int)>()
    let scoped = Collections.Generic.Dictionary<string, ResizeArray<range>>()
    let aliases = ResizeArray<string>()
    let addScope (ident: Ident) (scope: range) =
        names.Add(struct (ident.idRange.StartLine, ident.idRange.StartColumn)) |> ignore
        let list =
            match scoped.TryGetValue ident.idText with
            | true, list -> list
            | _ -> let list = ResizeArray<range>() in scoped.[ident.idText] <- list; list
        list.Add scope
    let rec addPat allowLong (scope: range) one =
        match one with
        | SynPat.Named(ident = SynIdent(ident = id)) | SynPat.OptionalVal(ident = id) -> addScope id scope
        | SynPat.LongIdent(longDotId = SynLongIdent(id = ids); extraId = extra; argPats = args) ->
            if allowLong && ids.Length = 1 then addScope ids.Head scope
            extra |> Option.iter (fun id -> addScope id scope)
            match args with
            | SynArgPats.Pats all -> all |> List.iter (addPat false scope)
            | SynArgPats.NamePatPairs(pats = all) -> all |> List.iter (fun (NamePatPairField(pat = p)) -> addPat false scope p)
        | SynPat.Typed(pat = inner) | SynPat.Paren(pat = inner) | SynPat.Attrib(pat = inner) -> addPat allowLong scope inner
        | SynPat.As(lhsPat = a; rhsPat = b) -> addPat false scope a; addPat true scope b
        | SynPat.Or(lhsPat = a; rhsPat = b) | SynPat.ListCons(lhsPat = a; rhsPat = b) -> addPat false scope a; addPat false scope b
        | SynPat.Tuple(elementPats = all) | SynPat.ArrayOrList(elementPats = all) | SynPat.Ands(pats = all) -> all |> List.iter (addPat false scope)
        | SynPat.Record(fieldPats = all) -> all |> List.iter (fun (NamePatPairField(pat = p)) -> addPat false scope p)
        | _ -> ()
    let rec walkExpr one =
        let walkClauses clauses =
            for SynMatchClause(pat = pat; whenExpr = w; resultExpr = r) in clauses do
                addPat false r.Range pat
                w |> Option.iter (fun we -> addPat false we.Range pat; walkExpr we)
                walkExpr r
        match one with
        | SynExpr.Lambda(parsedData = Some(pats, inner); body = body) ->
            pats |> List.iter (addPat false inner.Range)
            walkExpr inner
        | SynExpr.Lambda(body = body) -> walkExpr body
        | SynExpr.MatchLambda(matchClauses = clauses) -> walkClauses clauses
        | SynExpr.Match(expr = e; clauses = clauses) | SynExpr.MatchBang(expr = e; clauses = clauses) -> walkExpr e; walkClauses clauses
        | SynExpr.TryWith(tryExpr = t; withCases = clauses) -> walkExpr t; walkClauses clauses
        | SynExpr.TryFinally(tryExpr = t; finallyExpr = f) -> walkExpr t; walkExpr f
        | SynExpr.LetOrUse(letOrUse) ->
            for SynBinding(headPat = head; expr = rhs) in letOrUse.Bindings do
                walkExpr rhs
                addPat true letOrUse.Body.Range head
            walkExpr letOrUse.Body
        | SynExpr.For(ident = id; identBody = a; toBody = b; doBody = body) -> walkExpr a; walkExpr b; addScope id body.Range; walkExpr body
        | SynExpr.ForEach(pat = pat; enumExpr = e; bodyExpr = body) -> walkExpr e; addPat false body.Range pat; walkExpr body
        | SynExpr.App(funcExpr = f; argExpr = a) -> walkExpr f; walkExpr a
        | SynExpr.IfThenElse(ifExpr = i; thenExpr = t; elseExpr = e) -> walkExpr i; walkExpr t; e |> Option.iter walkExpr
        | SynExpr.Sequential(expr1 = a; expr2 = b) -> walkExpr a; walkExpr b
        | SynExpr.Paren(expr = e) | SynExpr.Typed(expr = e) | SynExpr.Do(expr = e) | SynExpr.DoBang(expr = e) | SynExpr.Lazy(expr = e)
        | SynExpr.Assert(expr = e) | SynExpr.Upcast(expr = e) | SynExpr.Downcast(expr = e) | SynExpr.InferredUpcast(expr = e)
        | SynExpr.InferredDowncast(expr = e) | SynExpr.TypeApp(expr = e) | SynExpr.YieldOrReturn(expr = e) | SynExpr.YieldOrReturnFrom(expr = e)
        | SynExpr.ComputationExpr(expr = e) | SynExpr.ArrayOrListComputed(expr = e) | SynExpr.DotGet(expr = e) | SynExpr.New(expr = e)
        | SynExpr.LongIdentSet(expr = e) -> walkExpr e
        | SynExpr.Tuple(exprs = all) | SynExpr.ArrayOrList(exprs = all) -> all |> List.iter walkExpr
        | SynExpr.While(whileExpr = w; doExpr = d) -> walkExpr w; walkExpr d
        | SynExpr.Set(targetExpr = a; rhsExpr = b) | SynExpr.DotSet(targetExpr = a; rhsExpr = b) -> walkExpr a; walkExpr b
        | SynExpr.DotIndexedGet(objectExpr = a; indexArgs = b) -> walkExpr a; walkExpr b
        | SynExpr.DotIndexedSet(objectExpr = a; indexArgs = b; valueExpr = c) -> walkExpr a; walkExpr b; walkExpr c
        | SynExpr.Record(copyInfo = copy; recordFields = fields) ->
            copy |> Option.iter (fst >> walkExpr)
            for one in fields do
                match one with
                | SynExprRecordFieldOrSpread.Field(field = SynExprRecordField(expr = e)) -> e |> Option.iter walkExpr
                | _ -> ()
        | SynExpr.InterpolatedString(contents = parts) ->
            for part in parts do
                match part with
                | SynInterpolatedStringPart.FillExpr(fillExpr = e) -> walkExpr e
                | _ -> ()
        | _ -> ()
    /// Where something gets its name.
    member _.Names = names
    member _.Aliases = List [ for one in aliases -> Text one ]
    member _.Scoped = scoped
    member _.All = List(List.ofSeq found)
    member _.Add(kind: string, path: string list, name: Name, start: pos, at: pos, body: pos, last: int, given: SynPat list, answer: pos option, self: string option, flags: (string * Json) list) =
        let path = String.concat "." (path @ [ name.Shown ])
        names.Add(struct (at.Line, at.Column)) |> ignore
        found.Add(Object([ "kind", Text kind; "name", Text path; "compiled", List(name.Compiled |> List.map Text); "start", place start; "at", place at; "body", place body
                           "last", Number last; "inputs", List(List.collect inputs given)
                           "answer", (match answer with Some one -> place one | None -> Nothing); "self", (match self with Some one -> Text one | None -> Nothing) ] @ flags))

    /// `let`, `member` and `new`. `prefix`: `get_` or `set_`.
    member this.Binding(path: string list, isField: bool, owner: string, SynBinding(attributes = attribs; isInline = isInline; isMutable = isMutable; valData = SynValData(memberFlags = flags; thisIdOpt = self); headPat = head; returnInfo = answer; expr = body; range = whole; trivia = trivia)) =
        let marks = attributes attribs
        // Its whole range begins with the comments for its documentation
        let start = earliest [ yield (if trivia.LeadingKeyword.IsSynthetic then head.Range.Start else trivia.LeadingKeyword.Range.Start); for one in attribs -> one.Range.Start ]
        let last = max whole.EndLine body.Range.EndLine
        let equals = match trivia.EqualsRange with Some one -> one.Start | None -> body.Range.Start
        let renamed = marks |> List.tryPick (fun one -> match one with "CompiledName", (SynExpr.Const(constant = SynConst.String(text = text)) | SynExpr.Paren(expr = SynExpr.Const(constant = SynConst.String(text = text)))) -> Some text | _ -> None)
        let answer, isNothing =
            match answer with
            | Some(SynBindingReturnInfo(typeName = kind; range = range)) -> Some range.Start, isUnit kind
            | None -> None, false
        let flagsOf = [ "nothing", Yes isNothing; "inline", Yes isInline; "test", Yes(marks |> List.exists (fun one -> isTest.Contains(fst one))) ]
        let rec given one =
            match one with
            | SynExpr.Lambda(parsedData = Some(pats, body)) -> pats @ given body
            | SynExpr.Paren(expr = inner) | SynExpr.Typed(expr = inner) -> given inner
            | _ -> []
        let rec isFunction one =
            match one with
            | SynExpr.Lambda _ | SynExpr.MatchLambda _ -> true
            | SynExpr.Paren(expr = inner) | SynExpr.Typed(expr = inner) -> isFunction inner
            | _ -> false
        let rec go head answer =
            match head with
            | SynPat.Typed(pat = inner; targetType = kind) -> go inner (Some kind.Range.Start)
            | SynPat.Paren(pat = inner) | SynPat.Attrib(pat = inner) -> go inner answer
            | SynPat.LongIdent(longDotId = SynLongIdent(id = ids); extraId = extra; argPats = args) when flags.IsSome || (match args with SynArgPats.Pats [] -> false | _ -> true) ->
                let ident = List.last ids
                let name = nameOf ident
                let given = match args with SynArgPats.Pats all -> all | SynArgPats.NamePatPairs(pats = _) -> []
                let self = match flags with Some one when one.IsInstance && ids.Length > 1 -> Some ids.Head.idText | _ -> None
                let path, name =
                    match flags |> Option.map _.MemberKind with
                    | Some SynMemberKind.Constructor -> List.take (path.Length - 1) path, { Shown = owner; Compiled = [ ".ctor" ] }
                    | Some SynMemberKind.PropertyGet -> path, { name with Compiled = [ "get_" + ident.idText ] }
                    | Some SynMemberKind.PropertySet -> path @ [ "(set)" ], { name with Compiled = [ "set_" + ident.idText ] }
                    | Some _ -> path, { name with Compiled = name.Compiled @ [ "get_" + ident.idText ] }
                    | None -> path, name
                let name = match renamed with Some text -> { name with Compiled = text :: name.Compiled } | None -> name
                given |> List.iter (addPat false body.Range)
                if self.IsSome then addScope ids.Head body.Range
                walkExpr body
                this.Add("function", path, name, start, ident.idRange.Start, equals, last, given, answer, self, flagsOf)
            | SynPat.Named(ident = SynIdent(ident = ident)) | SynPat.LongIdent(longDotId = SynLongIdent(id = [ ident ]); argPats = SynArgPats.Pats []) when not isMutable && isFunction body ->
                let name = nameOf ident
                let name = match renamed with Some text -> { name with Compiled = text :: name.Compiled } | None -> name
                let given = given body
                walkExpr body
                // The inputs stand behind the `=` here, so the head goes on to the last one of them
                let ends = match List.tryLast given with Some one -> one.Range.End | None -> equals
                this.Add("function", path, name, start, ident.idRange.Start, (if Position.posLt equals ends then Position.mkPos ends.Line (ends.Column + 1) else equals), last, given, answer, None, flagsOf)
            | _ when not isField ->
                walkExpr body
                let rec names one =
                    match one with
                    | SynPat.Named(ident = SynIdent(ident = ident)) -> [ ident.idText ]
                    | SynPat.LongIdent(longDotId = SynLongIdent(id = [ ident ]); argPats = SynArgPats.Pats []) -> [ ident.idText ]
                    | SynPat.LongIdent(argPats = SynArgPats.Pats all) | SynPat.Tuple(elementPats = all) | SynPat.ArrayOrList(elementPats = all) | SynPat.Ands(pats = all) -> List.collect names all
                    | SynPat.Typed(pat = inner) | SynPat.Paren(pat = inner) | SynPat.Attrib(pat = inner) -> names inner
                    | SynPat.As(lhsPat = a; rhsPat = b) | SynPat.Or(lhsPat = a; rhsPat = b) | SynPat.ListCons(lhsPat = a; rhsPat = b) -> names a @ names b
                    | _ -> []
                let name = match names head with [] -> "_" | all -> String.concat ", " all
                this.Add("value", path, { Shown = name; Compiled = names head |> List.collect (fun one -> [ one; "get_" + one ]) }, start, head.Range.Start, equals, last, [], answer, None, flagsOf)
            | _ -> walkExpr body
        go head answer

    member this.Members(scope: string list, isAnon: bool, path: string list, owner: string, whole: pos, members: SynMemberDefn list) =
        let isPart one = match one with SynMemberDefn.LetBindings(isStatic = false) | SynMemberDefn.AutoProperty(isStatic = false) | SynMemberDefn.ImplicitInherit _ -> true | _ -> false
        // What stands in the class itself runs when somebody makes one
        for one in members do
            match one with
            | SynMemberDefn.ImplicitCtor(ctorArgs = args; range = range) ->
                let last = members |> List.filter isPart |> List.fold (fun last one -> max last one.Range.EndLine) range.EndLine
                // What's static doesn't see what the constructor gets
                let isStatic one =
                    let isStatic (SynBinding(valData = SynValData(memberFlags = flags))) = match flags with Some flags -> not flags.IsInstance | None -> false
                    match one with
                    | SynMemberDefn.Member(memberDefn = one) | SynMemberDefn.GetSetMember(memberDefnForGet = Some one) | SynMemberDefn.GetSetMember(memberDefnForSet = Some one) -> isStatic one
                    | SynMemberDefn.LetBindings(isStatic = isStatic) | SynMemberDefn.AutoProperty(isStatic = isStatic) -> isStatic
                    | _ -> false
                for one in members do if not (isStatic one) then addPat false one.Range args
                let flags = [ "owner", List((scope @ path) |> List.map Text); "anon", Yes isAnon ]
                this.Add("function", List.take (path.Length - 1) path, { Shown = owner; Compiled = [ ".ctor" ] }, whole, range.Start, Position.mkPos args.Range.EndLine (args.Range.EndColumn + 1), last, [ args ], None, None, flags)
            | _ -> ()
        for one in members do
            match one with
            | SynMemberDefn.Member(memberDefn = binding) -> this.Binding(path, false, owner, binding)
            | SynMemberDefn.GetSetMember(memberDefnForGet = get; memberDefnForSet = set) -> [ get; set ] |> List.iter (Option.iter (fun one -> this.Binding(path, false, owner, one)))
            | SynMemberDefn.LetBindings(bindings = all; isStatic = isStatic) -> all |> List.iter (fun one -> this.Binding(path, not isStatic, owner, one))
            | SynMemberDefn.Interface(members = Some all) -> this.Members(scope, isAnon, path, owner, whole, all)
            | SynMemberDefn.AutoProperty(isStatic = true; ident = ident; range = range) ->
                this.Add("value", path, nameOf ident, range.Start, ident.idRange.Start, ident.idRange.End, range.EndLine, [], None, None, [])
            | _ -> ()

    member this.Declarations(scope: string list, isAnon: bool, path: string list, all: SynModuleDecl list) =
        for one in all do
            match one with
            | SynModuleDecl.Let(bindings = all) -> all |> List.iter (fun one -> this.Binding(path, false, "", one))
            | SynModuleDecl.NestedModule(moduleInfo = SynComponentInfo(longId = ids); decls = all) -> this.Declarations(scope, isAnon, path @ (ids |> List.map _.idText), all)
            | SynModuleDecl.NamespaceFragment fragment -> this.Module(scope, path, fragment)
            | SynModuleDecl.Expr(range = range) -> this.Add("value", path, { Shown = "do"; Compiled = [] }, range.Start, range.Start, range.Start, range.EndLine, [], None, None, [])
            | SynModuleDecl.Exception(range = range; exnDefn = SynExceptionDefn(members = members; exnRepr = SynExceptionDefnRepr(caseName = SynUnionCase(ident = SynIdent(ident = name))))) ->
                this.Members(scope, isAnon, path @ [ name.idText ], name.idText, range.Start, members)
            | SynModuleDecl.Types(typeDefns = all) ->
                for SynTypeDefn(typeInfo = SynComponentInfo(longId = ids; attributes = attribs; range = range); typeRepr = inside; members = more; trivia = trivia) in all do
                    let name = (List.last ids).idText
                    let own = match inside with SynTypeDefnRepr.ObjectModel(members = all) -> all | _ -> []
                    match inside with SynTypeDefnRepr.Simple(simpleRepr = SynTypeDefnSimpleRepr.TypeAbbrev _) -> aliases.Add name | _ -> ()
                    let start = earliest [ yield range.Start
                                           match trivia.LeadingKeyword with SynTypeDefnLeadingKeyword.Type one | SynTypeDefnLeadingKeyword.And one | SynTypeDefnLeadingKeyword.StaticType(staticRange = one) -> yield one.Start | _ -> ()
                                           for one in attribs -> one.Range.Start ]
                    this.Members(scope, isAnon, path @ [ name ], name, start, own @ more)
            | _ -> ()

    member this.Module(scope: string list, path: string list, SynModuleOrNamespace(longId = ids; kind = kind; decls = all)) =
        let isAnon = kind = SynModuleOrNamespaceKind.AnonModule
        let ns = if isAnon || kind = SynModuleOrNamespaceKind.GlobalNamespace then [] else ids |> List.map _.idText
        this.Declarations(scope @ ns, isAnon, path, all)

let rec holds defined one =
    match one with
    | IfDirectiveExpression.And(a, b) -> holds defined a && holds defined b
    | IfDirectiveExpression.Or(a, b) -> holds defined a || holds defined b
    | IfDirectiveExpression.Not a -> not (holds defined a)
    | IfDirectiveExpression.Ident name -> Set.contains name defined

/// The tokens that stand for the space in front of a line. To write a case as text takes half a millisecond, so each is asked once.
let isOffside =
    let known = Collections.Generic.Dictionary<FSharpTokenKind, bool>(HashIdentity.Structural)
    fun kind ->
        match known.TryGetValue kind with
        | true, found -> found
        | _ -> (let found = (string kind).StartsWith "Offside" in known.[kind] <- found; found)

let prefixes = set [ "+"; "-"; "%"; "%%"; "&"; "&&" ]

/// The lines between `#if`, `#else` and `#endif` that nobody compiles.
let leftOut defined directives =
    // Is it on here, and was one of the parts before?
    let rec go all open' out =
        match all, open' with
        | ConditionalDirectiveTrivia.If(expr = one; range = range) :: more, _ ->
            let isOn = holds defined one
            go more ((isOn, isOn, range.EndLine) :: open') out
        | ConditionalDirectiveTrivia.EndIf(range = range) :: more, (isOn, _, from) :: rest -> go more rest (if isOn then out else (from, range.StartLine) :: out)
        | (one: ConditionalDirectiveTrivia) :: more, (isOn, wasOn, from) :: rest ->
            let range, isNext = match one with ConditionalDirectiveTrivia.Else(range = range) -> range, not wasOn | ConditionalDirectiveTrivia.Elif(expr = one; range = range) -> range, not wasOn && holds defined one | _ -> Range.range0, false
            go more ((isNext, wasOn || isNext, range.EndLine) :: rest) (if isOn then out else (from, range.StartLine) :: out)
        | _ :: more, [] -> go more [] out
        | [], _ -> out
    go directives [] [] |> List.rev

/// All names with their lines, but not where something gets its name, and all comments with the place of what comes next. `noted`: what the parser says
/// about comments. It leaves those out that it takes for documentation. The third are the names of types with `| null` behind them, or `*` for a type
/// without a plain name. The last are the comments in lines that an `#if` leaves out.
let words (file: string) (text: string) (defines: string list) (out: (int * int) list) (given: Collections.Generic.HashSet<struct (int * int)>) (scoped: Collections.Generic.Dictionary<string, ResizeArray<range>>) (noted: CommentTrivia list) =
    let starts = [| yield 0; for at in 0 .. text.Length - 1 do if text.[at] = '\n' then yield at + 1 |]
    let offset (one: pos) = if one.Line > starts.Length then text.Length else min text.Length (starts.[one.Line - 1] + one.Column)
    let ends = dict [ for one in noted do match one with CommentTrivia.BlockComment range -> yield offset range.Start, offset range.End | _ -> () ]
    let isOut = Collections.Generic.HashSet<int>()
    for first, last in out do for line in first .. last do isOut.Add line |> ignore
    let isShadowed (word: string) (from: int) (pos: pos) =
        let mutable back = from - 1
        while back >= 0 && Char.IsWhiteSpace text.[back] do back <- back - 1
        if back >= 0 && text.[back] = '.' then false
        else
            match scoped.TryGetValue word with
            | true, ranges -> ranges |> Seq.exists (fun r -> Range.rangeContainsPos r pos)
            | _ -> false
    let names, spans, tokens = ResizeArray<Json>(), ResizeArray<struct (int * int)>(), ResizeArray<struct (int * int * bool)>()
    let see (token: FSharpToken) =
        let from, till = offset token.Range.Start, offset token.Range.End
        if till > from && not (isOffside token.Kind) then
            spans.Add(struct (from, till))
            tokens.Add(struct (from, till, token.IsIdentifier))
            let word = text.Substring(from, till - from)
            let isSign = word |> Seq.forall (fun one -> "!%&*+-./<=>?@^|~$:".Contains one)
            let isNamed = given.Contains(struct (token.Range.StartLine, token.Range.StartColumn))
            let add (word: string) = names.Add(List [ Text word; Number token.Range.StartLine ])
            if token.IsIdentifier && not isNamed then
                let trimmed = word.Trim '`'
                if not (isShadowed trimmed from token.Range.Start) then add trimmed
            if isSign && not isNamed then add (shownSign word)
            // `-x` calls `(~-)`
            if isSign && not isNamed && prefixes.Contains word then add ("(~" + word + ")")
    FSharpLexer.Tokenize(SourceText.ofString text, see, langVersion = "preview", filePath = file, conditionalDefines = defines)
    spans.Sort(fun (struct (a, _)) (struct (b, _)) -> compare a b)
    // Between the tokens there are only comments, brackets and keywords, and no text in quotes
    let comments = ResizeArray<struct (int * int)>()
    let lineOf (at: int) = let found = Array.BinarySearch(starts, at) in if found >= 0 then found + 1 else ~~~found
    let rec skip from till =
        if from < till then
            let line = lineOf from
            let next = if line < starts.Length then starts.[line] else text.Length
            if isOut.Contains line || text.[from] = '#' && text.Substring(starts.[line - 1], from - starts.[line - 1]).Trim() = "" then skip next till
            elif text.[from] = '/' && from + 1 < till && text.[from + 1] = '/' then
                let last = if text.[next - 1] = '\n' then next - 1 else next
                comments.Add(struct (from, last))
                skip next till
            elif ends.ContainsKey from then
                comments.Add(struct (from, ends.[from]))
                skip ends.[from] till
            else skip (from + 1) till
    let mutable at = 0
    for struct (from, till) in spans do
        skip at from
        at <- max at till
    skip at text.Length
    // What comes next, behind all other comments. Each of them is asked from the last one on, or a thousand lines of comments would be read a thousand times
    let behind: int[] = Array.zeroCreate comments.Count
    let rec next at (index: int) =
        if index < comments.Count && (let struct (from, _) = comments.[index] in at = from) then behind.[index]
        elif at < text.Length && (Char.IsWhiteSpace text.[at]) then next (at + 1) index
        elif at < text.Length && (isOut.Contains(lineOf at) || text.[at] = '#' && not (text.Substring(at).StartsWith "#\"")) then (let line = lineOf at in if line < starts.Length then next starts.[line] index else text.Length)
        else at
    let position at = let line = lineOf at in List [ Number line; Number(at - starts.[line - 1]) ]
    for index in comments.Count - 1 .. -1 .. 0 do
        let struct (_, till) = comments.[index]
        behind.[index] <- next till (index + 1)
    let shown = comments |> Seq.mapi (fun index (struct (from, till)) -> List [ position from; Text(text.Substring(from, till - from).TrimEnd '\r'); position behind.[index] ]) |> List.ofSeq
    // What stands before `| null`, as the compiler reads it: `->` is one sign there, and a name can have anything in it between ` `` `
    // Some signs come twice, and the `|` itself has another name before `null` and isn't among them
    let tokens = tokens |> Seq.distinctBy (fun (struct (from, _, _)) -> from) |> Seq.sortBy (fun (struct (from, _, _)) -> from) |> ResizeArray
    let word at = if at < 0 then "" else (let struct (from, till, _) = tokens.[at] in text.Substring(from, till - from))
    let rec nameAt at =
        if at < 0 then "*"
        else
            let struct (_, _, isName) = tokens.[at]
            let here = word at
            if isName then (if word (at - 1) = "'" || word (at - 1) = "^" then "*" else here.Trim '`')
            elif here <> "" && here |> Seq.forall (fun one -> one = '>') then opened (at - 1) here.Length
            // An array is one of .NET's own types, and those can always be null
            elif here = "]" && (word (at - 1) = "[" || word (at - 1) = ",") then "[]"
            else "*"
    // The `<` that belongs to it
    and opened at deep =
        let here = word at
        if at < 0 then "*"
        elif here <> "" && here |> Seq.forall (fun one -> one = '<' || one = '>') then
            let deep = deep + (here |> Seq.sumBy (fun one -> if one = '>' then 1 else -1))
            if deep > 0 then opened (at - 1) deep elif deep = 0 then nameAt (at - 1) else "*"
        elif here <> "->" && not (here.StartsWith '"' || here.StartsWith '`') && here |> Seq.exists (fun one -> one = '<' || one = '>') then "*"
        else opened (at - 1) deep
    let nullable =
        [ for at in 1 .. tokens.Count - 1 do
            if word at = "null" then
                let struct (from, _, _), struct (_, till, _) = tokens.[at], tokens.[at - 1]
                let before = word (at - 1)
                if before = "|" then yield Text(nameAt (at - 2))
                elif before.EndsWith '|' then yield Text "*"
                elif till < from && text.IndexOf('|', till, from - till) >= 0 then yield Text(nameAt (at - 1)) ]
    // Nobody reads what an `#if` leaves out, and a line for a check in there has to be told
    let unread =
        [ for line in Seq.sort isOut do
            if line <= starts.Length then
                let whole = text.Substring(starts.[line - 1], (if line < starts.Length then starts.[line] else text.Length) - starts.[line - 1])
                match [ "//"; "(*" ] |> List.map (fun (one: string) -> whole.IndexOf(one, StringComparison.Ordinal)) |> List.filter (fun one -> one >= 0) with
                | [] -> if whole.Contains "holds" then yield List [ Number line; Text("//" + whole.TrimEnd()) ]
                | all -> yield List [ Number line; Text(whole.Substring(List.min all).TrimEnd()) ] ]
    List(List.ofSeq names), List shown, List nullable, List unread

/// The compiler loads a library with this attribute and runs what's in it, and nothing of a project may run here.
let provider = "TypeProviderAssemblyAttribute"

let hasProvider (file: string) =
    use all = new PEReader(File.OpenRead file)
    all.HasMetadata
    && (let all = all.GetMetadataReader()
        let nameOf (one: EntityHandle) =
            match one.Kind with
            | HandleKind.TypeReference -> all.GetString (all.GetTypeReference(TypeReferenceHandle.op_Explicit one)).Name
            | HandleKind.TypeDefinition -> all.GetString (all.GetTypeDefinition(TypeDefinitionHandle.op_Explicit one)).Name
            | _ -> provider // Nobody knows
        all.IsAssembly
        && all.GetAssemblyDefinition().GetCustomAttributes()
           |> Seq.exists (fun one ->
               let maker = all.GetCustomAttribute(one).Constructor
               match maker.Kind with
               | HandleKind.MemberReference -> nameOf (all.GetMemberReference(MemberReferenceHandle.op_Explicit maker)).Parent = provider
               | _ -> nameOf (TypeDefinitionHandle.op_Implicit (all.GetMethodDefinition(MethodDefinitionHandle.op_Explicit maker).GetDeclaringType())) = provider))

/// The same library for the compiler, but if it has a type provider, one in which the attribute has another name. All else in it stays what it is, and
/// whoever uses the types that the provider would make doesn't compile then.
let withoutProvider =
    let known = Collections.Generic.Dictionary<_, string>()
    fun (file: string) ->
        let about = FileInfo file
        if not about.Exists then file else
        let key = file, about.LastWriteTimeUtc, about.Length
        match known.TryGetValue key with
        | true, one -> one
        | _ ->
            let one =
                if not (hasProvider file) then file else
                let bytes, name = File.ReadAllBytes file, Encoding.UTF8.GetBytes provider
                let mutable at = bytes.AsSpan().IndexOf(ReadOnlySpan name)
                while at >= 0 do
                    bytes.[at] <- byte 'X'
                    at <- bytes.AsSpan().IndexOf(ReadOnlySpan name)
                let folder = Directory.CreateDirectory(Path.Combine(Environment.CurrentDirectory, $"without{known.Count}")).FullName
                let copy = Path.Combine(folder, Path.GetFileName file)
                File.WriteAllBytes(copy, bytes)
                if hasProvider copy then failwith $"{file} has a type provider, and nothing of a project runs here"
                copy
            known.[key] <- one
            one

/// Whatever the compiler opens by itself goes through here, and it opens what a source file tells it to: `[<assembly: AssemblyKeyFile "/a/pipe">]`. It would wait
/// for a pipe, and never come to the end of a device. `ask`: why nobody can open it, and nothing if it's fine.
type OnlyFiles(ask: string -> string list -> string list) =
    inherit DefaultFileSystem()
    let known = Collections.Generic.HashSet<string>()
    /// Somebody has looked at these before, and at no others.
    member _.Know(files: string seq) =
        lock known (fun () ->
            known.Clear()
            for one in files do known.Add(Path.GetFullPath one) |> ignore)
    override _.OpenFileForReadShim(file, ?useMemoryMappedFile, ?shouldShadowCopy) =
        let path = Path.GetFullPath file
        let isLibrary = List.contains ((Path.GetExtension path).ToLowerInvariant()) [ ".dll"; ".exe"; ".netmodule"; ".winmd" ]
        lock known (fun () ->
            if not (known.Contains path) && File.Exists path then
                match ask (if isLibrary then "can read libraries" else "can read texts") [ path ] with
                | [ "" ] -> known.Add path |> ignore
                | why -> raise (IOException $"{path} can't be read: {List.head why}"))
        base.OpenFileForReadShim(file, ?useMemoryMappedFile = useMemoryMappedFile, ?shouldShadowCopy = shouldShadowCopy)

/// `--read:`: a file that only gets read, and not compiled, since something before it can't be read.
/// `ask`: why nobody can open these files, libraries or texts, and nothing for those that are fine. Whoever asks for a script's own ones hasn't seen them before.
/// `tell`: what's in the files. That's known then even if the compiler never comes back.
let look (checker: FSharpChecker) (onlyFiles: OnlyFiles) (ask: string -> string list -> string list) (tell: Json -> unit) (args: string[]) =
    let onlyRead, args = args |> Array.partition _.StartsWith("--read:")
    let defines = "COMPILED" :: [ for one in args do if one.StartsWith "--define:" then yield one.Substring 9 ]
    let isCompiled = args |> Array.exists (fun one -> not (one.StartsWith "-"))
    let files = Array.append (args |> Array.filter (fun one -> not (one.StartsWith "-"))) (onlyRead |> Array.map _.Substring(7))
    let run work = Async.RunSynchronously work
    let mutable hasNoName = false
    let alsoRead, libraries, refused, folders = ResizeArray<Json>(), ResizeArray<Json>(), ResizeArray<Json>(), ResizeArray<string>()
    // A file that isn't there yet would count as soon as somebody writes it, so the answer depends on all places where it could be
    let find (from: string) (other: string) =
        let all = [ for folder in Seq.append folders [ from ] -> Path.GetFullPath(Path.Combine(folder, other)) ] |> List.distinct
        alsoRead.AddRange(List.map Text all)
        List.tryFind File.Exists all
    let seen, order = Collections.Generic.HashSet<string>(), ResizeArray<string>()
    let rec read (file: string) =
        if not (seen.Add(Path.GetFullPath file)) then [] else
        [ let text = File.ReadAllText file
          // The parser believes that somebody edits the file, and the compiler doesn't. And the compiler always has `COMPILED`, where a script has none
          let unread = RegularExpressions.Regex.Match(text, @"(?m)^\s*#(if|elif)\b.*\b(EDITING" + (if List.contains "INTERACTIVE" defines then "|COMPILED" else "") + @")\b")
          if unread.Success then failwith $"{file}: `{unread.Groups.[2].Value}` in an `#if` isn't read here"
          let options = { FSharpParsingOptions.Default with SourceFiles = files; ConditionalDefines = defines; LangVersionText = "preview" }
          let parsed = run (checker.ParseFile(file, SourceText.ofString text, options, cache = false))
          match parsed.ParseTree with
          | ParsedInput.SigFile(ParsedSigFileInput(trivia = trivia)) ->
              let out = leftOut (Set.ofList defines) trivia.ConditionalDirectives
              let empty = Found()
              let _, comments, nullable, _ = words file text defines out empty.Names empty.Scoped trivia.CodeComments
              yield Object [ "file", Text file; "comments", comments; "nullable", nullable ]
          | ParsedInput.ImplFile(ParsedImplFileInput(contents = contents; hashDirectives = above; trivia = trivia)) ->
              let rec below decls = [ for one in decls do match one with SynModuleDecl.HashDirective(hashDirective = one) -> yield one | SynModuleDecl.NestedModule(decls = all) -> yield! below all | _ -> () ]
              let hashes = above @ [ for SynModuleOrNamespace(decls = all) in contents do yield! below all ]
              let hashes = [ for ParsedHashDirective(ident = kind; args = values; range = range) in hashes do
                               for one in values do
                                   match one with
                                   | ParsedHashDirectiveArgument.String(value = other) | ParsedHashDirectiveArgument.SourceIdentifier(value = other) -> yield kind, other, range.StartLine
                                   | _ -> () ]
              let from = Path.GetDirectoryName file
              for kind, other, _ in hashes do if kind = "I" then folders.Add(Path.GetFullPath(Path.Combine(from, other)))
              for kind, other, line in hashes do
                  match kind with
                  | "r" | "i" when Text.RegularExpressions.Regex.IsMatch(other, @"^\s*\w\w+\s*:") ->
                      refused.Add(List [ Text file; Number line; Text $"`{other}` would have to be fetched, and nothing gets fetched here" ])
                  | "r" ->
                      // The compiler also finds it without an ending, or with a version behind it
                      let names = List.distinct [ for name in [ other; (other.Split ',').[0].Trim() ] do yield! [ name; name + ".dll"; name + ".exe" ] ]
                      let all = [ for name in names do for folder in Seq.append folders [ from ] -> Path.GetFullPath(Path.Combine(folder, name)) ] |> List.filter File.Exists
                      for one, why in List.zip all (ask "can read libraries" all) do
                          if why <> "" then refused.Add(List [ Text file; Number line; Text $"`{other}` can't be read: {why}" ])
                          elif hasProvider one then refused.Add(List [ Text file; Number line; Text $"`{other}` has a type provider, and the compiler would run that. Nothing that belongs to a project runs here" ])
                      find from other |> Option.iter (Text >> libraries.Add)
                  | "load" ->
                      match find from other with
                      | Some found ->
                          match ask "can read texts" [ found ] with
                          | [ "" ] -> yield! read found
                          | why -> refused.Add(List [ Text file; Number line; Text $"`{other}` isn't read: {List.head why}" ])
                      | None -> ()
                  | _ -> ()
              order.Add file
              hasNoName <- contents |> List.exists (fun (SynModuleOrNamespace(kind = kind)) -> kind = SynModuleOrNamespaceKind.AnonModule)
              let found = Found()
              contents |> List.iter (fun one -> found.Module([], [], one))
              let out = leftOut (Set.ofList defines) trivia.ConditionalDirectives
              let names, comments, nullable, unread = words file text defines out found.Names found.Scoped trivia.CodeComments
              yield Object [ "file", Text file; "declarations", found.All; "words", names; "comments", comments; "nullable", nullable; "aliases", found.Aliases; "unread", unread
                             "left_out", List [ for first, last in out -> List [ Number first; Number last ] ] ] ]
    let files = [ for one in files do yield! read one ]
    tell (Object [ "files", List files; "read", List(List.ofSeq alsoRead); "libraries", List(List.ofSeq libraries); "exe", Yes hasNoName ])
    // A lone file without a name for its module can only be a program
    let args = args |> Array.map (fun one -> if one <> "--target:lone" then one elif hasNoName then "--target:exe" else "--target:library")
    // What gets loaded comes in the order in which a script would run it. The compiler mixes that up if two files load the same one
    let args = if List.contains "INTERACTIVE" defines then Array.concat [ args |> Array.filter (fun one -> one.StartsWith "-"); [| for one in List.distinct (List.ofSeq folders) -> "-I:" + one |]; order.ToArray() ] else args
    // Whatever the compiler shouldn't get is told here, and what's in the files is known all the same
    let refuse (why: string) = refused.Add(List [ Text ""; Number 0; Text why ])
    // In the topmost folder, the name of a file looks like an option to the compiler
    for one in args do if not (one.StartsWith "-") && (not (Path.IsPathRooted one) || one.LastIndexOf '/' = 0) then refuse $"nobody can hand {one} to the compiler"
    let library (one: string) = try withoutProvider one with error -> refuse $"{one} can't be read: {error.Message}"; one
    let args = args |> Array.map (fun one -> if one.StartsWith "-r:" then "-r:" + library (one.Substring 3) else one)
    onlyFiles.Know [ for one in args do if one.StartsWith "-r:" then yield one.Substring 3 elif not (one.StartsWith "-") then yield one ]
    let said, failed = if refused.Count > 0 || not isCompiled then [||], None else run (checker.Compile(Array.append [| "fsc.dll" |] args))
    let errors = [ for one in said do if one.Severity = FSharpDiagnosticSeverity.Error then yield List [ Text one.FileName; Number one.StartLine; Text one.Message ] ]
    let errors = List.ofSeq refused @ errors
    let errors = match failed with Some one when errors.IsEmpty -> [ List [ Text ""; Number 0; Text one.Message ] ] | _ -> errors
    Object [ "errors", List errors ]

/// Takes the first one of these files that's there out of a package.
let unpack (package: string) (into: string) (names: string list) =
    use all = Compression.ZipFile.OpenRead package
    match List.tryPick (all.GetEntry >> Option.ofObj) names with
    | Some one -> Compression.ZipFileExtensions.ExtractToFile(one, into, true)
    | None -> failwith $"none of {names} is in there"
    Object [ "errors", List [] ]

[<EntryPoint>]
let main args =
    Console.InputEncoding <- UTF8Encoding false
    let out = new StreamWriter(Console.OpenStandardOutput(), UTF8Encoding false)
    // Whatever the compiler prints itself isn't an answer
    Console.SetOut TextWriter.Null
    let tell (what: Json) =
        let text = StringBuilder()
        write text what
        lock out (fun () ->
            out.WriteLine(text.ToString())
            out.Flush())
    let stop (why: string) = lock out (fun () -> tell (Object [ "stopped", Text why ]); exit 3)
    let ask (kind: string) (files: string list) =
        if files.IsEmpty then [] else
        tell (Object [ kind, List(List.map Text files) ])
        List.ofArray (Console.In.ReadLine().Split '\000')
    // Whatever the compiler has a reason to load, and whoever tells it to: nothing runs in here that isn't .NET's own or this. That's asked before the first
    // line of it can run
    let own = [ for one in [ AppContext.BaseDirectory; Path.GetDirectoryName(typeof<FSharpChecker>.Assembly.Location); Path.GetDirectoryName(typeof<obj>.Assembly.Location) ] -> Path.TrimEndingDirectorySeparator one + string Path.DirectorySeparatorChar ]
    AppDomain.CurrentDomain.add_AssemblyLoad (fun _ one ->
        let one = one.LoadedAssembly
        if not one.IsDynamic && not (List.exists (fun (folder: string) -> one.Location.StartsWith folder) own) then
            stop $"the compiler would run {one.FullName} here, and nothing of a project runs here")
    // No project takes that long. But a few lines can be enough to keep the compiler busy for years. While others have the processor, only the minutes count
    let worked () = Diagnostics.Process.GetCurrentProcess().TotalProcessorTime.TotalSeconds
    let mostMinutes, mostSeconds = 20.0, float args[0]
    let work = ref None
    let isLate _ =
        match work.Value with
        | Some struct (start: DateTime, before, most) when worked () - before > most || (DateTime.UtcNow - start).TotalMinutes > mostMinutes -> stop "the F# compiler had no answer after many minutes"
        | _ -> ()
    let clock = new Threading.Timer(isLate, null, 1000, 1000)
    let checker = FSharpChecker.Create()
    let files = OnlyFiles ask
    FileSystemAutoOpens.FileSystem <- files
    let rec serve () =
        match Console.In.ReadLine() with
        | null -> 0
        | "" ->
            checker.ClearLanguageServiceRootCachesAndCollectAndFinalizeAllTransients()
            serve ()
        | request ->
            let args = (File.ReadAllText request).Split '\000'
            let answer =
                try
                  match List.ofArray args with
                  | "--unpack" :: package :: into :: names -> unpack package into names
                  | _ ->
                    let sources = args |> Array.filter (fun one -> not (one.StartsWith "-") || one.StartsWith "--read:") |> Array.map (fun one -> FileInfo(one.Replace("--read:", "")))
                    let bytes = sources |> Array.sumBy (fun one -> if one.Exists then one.Length else 0L)
                    // 100 seconds more for each million of bytes
                    work.Value <- Some struct (DateTime.UtcNow, worked (), mostSeconds + float bytes / 10000.0)
                    look checker files ask tell args
                with one -> Object [ "errors", List [ List [ Text ""; Number 0; Text one.Message ] ] ]
            work.Value <- None
            tell answer
            serve ()
    let last = serve ()
    clock.Dispose()
    last
