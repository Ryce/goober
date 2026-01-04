use super::Analyzer;
use crate::config::Config;
use crate::{DeadCodeItem, DeadCodeKind};
use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use swc_common::sync::Lrc;
use swc_common::{FileName, SourceMap};
use swc_ecma_ast::*;
use swc_ecma_parser::{lexer::Lexer, Parser, StringInput, Syntax};
use walkdir::WalkDir;

/// Helper to convert SWC Str value to String
fn str_value_to_string(s: &Str) -> String {
    // In newer SWC, the value is Wtf8Atom which needs special handling
    // Use as_str() for valid UTF-8, fallback to lossy conversion
    match s.value.as_str() {
        Some(str_val) => str_val.to_string(),
        None => String::from_utf8_lossy(s.value.as_bytes()).to_string(),
    }
}

/// JavaScript/TypeScript analyzer
pub struct JsTsAnalyzer;

impl JsTsAnalyzer {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JsTsAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl Analyzer for JsTsAnalyzer {
    fn supported_extensions(&self) -> &[&str] {
        &["js", "jsx", "ts", "tsx", "mjs", "mts"]
    }

    fn name(&self) -> &str {
        "JavaScript/TypeScript"
    }

    fn analyze(&self, path: &Path, config: &Config) -> Result<Vec<DeadCodeItem>> {
        let mut items = Vec::new();

        // Collect all files to analyze
        let files = collect_files(path, config, self.supported_extensions())?;

        // Build the project graph
        let graph = build_project_graph(&files)?;

        // Find dead imports in each file
        for file in &files {
            if let Ok(file_items) = analyze_file(file, &graph, config) {
                items.extend(file_items);
            }
        }

        // Find unused exports across the project
        let unused_exports = find_unused_exports(&graph, &files, config);
        items.extend(unused_exports);

        Ok(items)
    }
}

/// Collect all files to analyze
fn collect_files(path: &Path, config: &Config, extensions: &[&str]) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();

    for entry in WalkDir::new(path)
        .follow_links(true)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();

        if !path.is_file() {
            continue;
        }

        // Check extension
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !extensions.contains(&ext) {
            continue;
        }

        // Check ignore patterns
        if config.should_ignore(path) {
            continue;
        }

        // Check include patterns
        if !config.should_include(path) {
            continue;
        }

        files.push(path.to_path_buf());
    }

    Ok(files)
}

/// Information about a file's imports and exports
#[derive(Debug, Default)]
struct FileInfo {
    /// Exports from this file (name -> line number)
    exports: HashMap<String, ExportInfo>,
    /// Imports in this file
    imports: Vec<ImportInfo>,
    /// Local declarations (functions, variables, etc.)
    declarations: HashMap<String, DeclarationInfo>,
    /// Used identifiers in this file
    used_identifiers: HashSet<String>,
}

#[derive(Debug, Clone)]
struct ExportInfo {
    line: usize,
    column: usize,
    span: (usize, usize, usize, usize),
    is_default: bool,
    is_reexport: bool,
}

#[derive(Debug)]
struct ImportInfo {
    source: String,
    specifiers: Vec<ImportSpecifierInfo>,
    line: usize,
    column: usize,
    span: (usize, usize, usize, usize),
}

#[derive(Debug)]
struct ImportSpecifierInfo {
    local: String,
    imported: Option<String>,
    is_default: bool,
    is_namespace: bool,
}

#[derive(Debug)]
struct DeclarationInfo {
    line: usize,
    column: usize,
    span: (usize, usize, usize, usize),
    kind: &'static str,
}

/// Project-wide import/export graph
#[derive(Debug, Default)]
struct ProjectGraph {
    /// Map of file path to file info
    files: HashMap<PathBuf, FileInfo>,
    /// Map of exported name to files that import it
    import_usage: HashMap<(PathBuf, String), HashSet<PathBuf>>,
}

/// Build the project graph by parsing all files
fn build_project_graph(files: &[PathBuf]) -> Result<ProjectGraph> {
    let mut graph = ProjectGraph::default();

    // First pass: parse all files and collect exports/imports
    for file in files {
        if let Ok(info) = parse_file(file) {
            graph.files.insert(file.clone(), info);
        }
    }

    // Second pass: resolve imports to exports
    for (file_path, info) in &graph.files {
        for import in &info.imports {
            let resolved = resolve_import(file_path, &import.source, files);
            if let Some(target_path) = resolved {
                for spec in &import.specifiers {
                    let export_name = if spec.is_default {
                        "default".to_string()
                    } else if spec.is_namespace {
                        "*".to_string()
                    } else {
                        spec.imported.clone().unwrap_or_else(|| spec.local.clone())
                    };

                    graph
                        .import_usage
                        .entry((target_path.clone(), export_name))
                        .or_default()
                        .insert(file_path.clone());
                }
            }
        }
    }

    Ok(graph)
}

/// Parse a file and extract imports/exports/declarations
fn parse_file(path: &Path) -> Result<FileInfo> {
    let source = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;

    let cm: Lrc<SourceMap> = Default::default();
    let fm = cm.new_source_file(FileName::Real(path.to_path_buf()).into(), source.clone());

    let is_typescript = matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("ts") | Some("tsx") | Some("mts")
    );

    let is_jsx = matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("jsx") | Some("tsx")
    );

    let syntax = if is_typescript {
        Syntax::Typescript(swc_ecma_parser::TsSyntax {
            tsx: is_jsx,
            decorators: true,
            ..Default::default()
        })
    } else {
        Syntax::Es(swc_ecma_parser::EsSyntax {
            jsx: is_jsx,
            decorators: true,
            ..Default::default()
        })
    };

    let lexer = Lexer::new(syntax, Default::default(), StringInput::from(&*fm), None);
    let mut parser = Parser::new_from(lexer);

    let module = parser
        .parse_module()
        .map_err(|e| anyhow::anyhow!("Parse error in {}: {:?}", path.display(), e))?;

    let mut info = FileInfo::default();

    // Extract imports, exports, and declarations
    for item in &module.body {
        match item {
            ModuleItem::ModuleDecl(decl) => {
                process_module_decl(decl, &mut info, &source, &cm);
            }
            ModuleItem::Stmt(stmt) => {
                process_stmt(stmt, &mut info, &source, &cm);
            }
        }
    }

    // Collect used identifiers
    collect_used_identifiers(&module, &mut info);

    Ok(info)
}

fn process_module_decl(decl: &ModuleDecl, info: &mut FileInfo, source: &str, cm: &Lrc<SourceMap>) {
    match decl {
        ModuleDecl::Import(import) => {
            let loc = cm.lookup_char_pos(import.span.lo);
            let end_loc = cm.lookup_char_pos(import.span.hi);

            let mut specifiers = Vec::new();
            for spec in &import.specifiers {
                match spec {
                    ImportSpecifier::Named(named) => {
                        specifiers.push(ImportSpecifierInfo {
                            local: named.local.sym.to_string(),
                            imported: named.imported.as_ref().map(|i| match i {
                                ModuleExportName::Ident(id) => id.sym.to_string(),
                                ModuleExportName::Str(s) => str_value_to_string(s),
                            }),
                            is_default: false,
                            is_namespace: false,
                        });
                    }
                    ImportSpecifier::Default(def) => {
                        specifiers.push(ImportSpecifierInfo {
                            local: def.local.sym.to_string(),
                            imported: None,
                            is_default: true,
                            is_namespace: false,
                        });
                    }
                    ImportSpecifier::Namespace(ns) => {
                        specifiers.push(ImportSpecifierInfo {
                            local: ns.local.sym.to_string(),
                            imported: None,
                            is_default: false,
                            is_namespace: true,
                        });
                    }
                }
            }

            info.imports.push(ImportInfo {
                source: str_value_to_string(&import.src),
                specifiers,
                line: loc.line,
                column: loc.col_display + 1,
                span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
            });
        }
        ModuleDecl::ExportDecl(export) => {
            let loc = cm.lookup_char_pos(export.span.lo);
            let end_loc = cm.lookup_char_pos(export.span.hi);

            match &export.decl {
                Decl::Fn(f) => {
                    info.exports.insert(
                        f.ident.sym.to_string(),
                        ExportInfo {
                            line: loc.line,
                            column: loc.col_display + 1,
                            span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                            is_default: false,
                            is_reexport: false,
                        },
                    );
                }
                Decl::Class(c) => {
                    info.exports.insert(
                        c.ident.sym.to_string(),
                        ExportInfo {
                            line: loc.line,
                            column: loc.col_display + 1,
                            span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                            is_default: false,
                            is_reexport: false,
                        },
                    );
                }
                Decl::Var(var) => {
                    for decl in &var.decls {
                        if let Pat::Ident(ident) = &decl.name {
                            info.exports.insert(
                                ident.sym.to_string(),
                                ExportInfo {
                                    line: loc.line,
                                    column: loc.col_display + 1,
                                    span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                                    is_default: false,
                                    is_reexport: false,
                                },
                            );
                        }
                    }
                }
                Decl::TsInterface(iface) => {
                    info.exports.insert(
                        iface.id.sym.to_string(),
                        ExportInfo {
                            line: loc.line,
                            column: loc.col_display + 1,
                            span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                            is_default: false,
                            is_reexport: false,
                        },
                    );
                }
                Decl::TsTypeAlias(alias) => {
                    info.exports.insert(
                        alias.id.sym.to_string(),
                        ExportInfo {
                            line: loc.line,
                            column: loc.col_display + 1,
                            span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                            is_default: false,
                            is_reexport: false,
                        },
                    );
                }
                Decl::TsEnum(e) => {
                    info.exports.insert(
                        e.id.sym.to_string(),
                        ExportInfo {
                            line: loc.line,
                            column: loc.col_display + 1,
                            span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                            is_default: false,
                            is_reexport: false,
                        },
                    );
                }
                _ => {}
            }
        }
        ModuleDecl::ExportDefaultDecl(export) => {
            let loc = cm.lookup_char_pos(export.span.lo);
            let end_loc = cm.lookup_char_pos(export.span.hi);

            info.exports.insert(
                "default".to_string(),
                ExportInfo {
                    line: loc.line,
                    column: loc.col_display + 1,
                    span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                    is_default: true,
                    is_reexport: false,
                },
            );
        }
        ModuleDecl::ExportDefaultExpr(export) => {
            let loc = cm.lookup_char_pos(export.span.lo);
            let end_loc = cm.lookup_char_pos(export.span.hi);

            info.exports.insert(
                "default".to_string(),
                ExportInfo {
                    line: loc.line,
                    column: loc.col_display + 1,
                    span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                    is_default: true,
                    is_reexport: false,
                },
            );
        }
        ModuleDecl::ExportNamed(export) => {
            let loc = cm.lookup_char_pos(export.span.lo);
            let end_loc = cm.lookup_char_pos(export.span.hi);

            for spec in &export.specifiers {
                match spec {
                    ExportSpecifier::Named(named) => {
                        let name = match &named.exported {
                            Some(ModuleExportName::Ident(id)) => id.sym.to_string(),
                            Some(ModuleExportName::Str(s)) => str_value_to_string(s),
                            None => match &named.orig {
                                ModuleExportName::Ident(id) => id.sym.to_string(),
                                ModuleExportName::Str(s) => str_value_to_string(s),
                            },
                        };

                        info.exports.insert(
                            name,
                            ExportInfo {
                                line: loc.line,
                                column: loc.col_display + 1,
                                span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                                is_default: false,
                                is_reexport: export.src.is_some(),
                            },
                        );
                    }
                    ExportSpecifier::Default(_) => {
                        info.exports.insert(
                            "default".to_string(),
                            ExportInfo {
                                line: loc.line,
                                column: loc.col_display + 1,
                                span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                                is_default: true,
                                is_reexport: export.src.is_some(),
                            },
                        );
                    }
                    ExportSpecifier::Namespace(ns) => {
                        let name = match &ns.name {
                            ModuleExportName::Ident(id) => id.sym.to_string(),
                            ModuleExportName::Str(s) => str_value_to_string(s),
                        };
                        info.exports.insert(
                            name,
                            ExportInfo {
                                line: loc.line,
                                column: loc.col_display + 1,
                                span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                                is_default: false,
                                is_reexport: true,
                            },
                        );
                    }
                }
            }
        }
        ModuleDecl::ExportAll(export) => {
            let loc = cm.lookup_char_pos(export.span.lo);
            let end_loc = cm.lookup_char_pos(export.span.hi);

            info.exports.insert(
                "*".to_string(),
                ExportInfo {
                    line: loc.line,
                    column: loc.col_display + 1,
                    span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                    is_default: false,
                    is_reexport: true,
                },
            );
        }
        _ => {}
    }
}

fn process_stmt(stmt: &Stmt, info: &mut FileInfo, _source: &str, cm: &Lrc<SourceMap>) {
    match stmt {
        Stmt::Decl(decl) => match decl {
            Decl::Fn(f) => {
                let loc = cm.lookup_char_pos(f.function.span.lo);
                let end_loc = cm.lookup_char_pos(f.function.span.hi);

                info.declarations.insert(
                    f.ident.sym.to_string(),
                    DeclarationInfo {
                        line: loc.line,
                        column: loc.col_display + 1,
                        span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                        kind: "function",
                    },
                );
            }
            Decl::Var(var) => {
                for decl in &var.decls {
                    if let Pat::Ident(ident) = &decl.name {
                        let loc = cm.lookup_char_pos(decl.span.lo);
                        let end_loc = cm.lookup_char_pos(decl.span.hi);

                        info.declarations.insert(
                            ident.sym.to_string(),
                            DeclarationInfo {
                                line: loc.line,
                                column: loc.col_display + 1,
                                span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                                kind: "variable",
                            },
                        );
                    }
                }
            }
            Decl::Class(c) => {
                let loc = cm.lookup_char_pos(c.class.span.lo);
                let end_loc = cm.lookup_char_pos(c.class.span.hi);

                info.declarations.insert(
                    c.ident.sym.to_string(),
                    DeclarationInfo {
                        line: loc.line,
                        column: loc.col_display + 1,
                        span: (loc.line, loc.col_display + 1, end_loc.line, end_loc.col_display + 1),
                        kind: "class",
                    },
                );
            }
            _ => {}
        },
        _ => {}
    }
}

/// Collect all used identifiers in the module
fn collect_used_identifiers(module: &Module, info: &mut FileInfo) {
    use swc_ecma_ast::*;

    fn visit_expr(expr: &Expr, used: &mut HashSet<String>) {
        match expr {
            Expr::Ident(ident) => {
                used.insert(ident.sym.to_string());
            }
            Expr::Call(call) => {
                if let Callee::Expr(callee) = &call.callee {
                    visit_expr(callee, used);
                }
                for arg in &call.args {
                    visit_expr(&arg.expr, used);
                }
            }
            Expr::Member(member) => {
                visit_expr(&member.obj, used);
            }
            Expr::Bin(bin) => {
                visit_expr(&bin.left, used);
                visit_expr(&bin.right, used);
            }
            Expr::Assign(assign) => {
                visit_expr(&assign.right, used);
            }
            Expr::Arrow(arrow) => {
                visit_block_stmt_or_expr(&arrow.body, used);
            }
            Expr::Fn(f) => {
                if let Some(body) = &f.function.body {
                    visit_block_stmt(body, used);
                }
            }
            Expr::Object(obj) => {
                for prop in &obj.props {
                    if let PropOrSpread::Prop(prop) = prop {
                        match &**prop {
                            Prop::KeyValue(kv) => {
                                visit_expr(&kv.value, used);
                            }
                            Prop::Shorthand(ident) => {
                                used.insert(ident.sym.to_string());
                            }
                            _ => {}
                        }
                    }
                }
            }
            Expr::Array(arr) => {
                for elem in arr.elems.iter().flatten() {
                    visit_expr(&elem.expr, used);
                }
            }
            Expr::Cond(cond) => {
                visit_expr(&cond.test, used);
                visit_expr(&cond.cons, used);
                visit_expr(&cond.alt, used);
            }
            Expr::New(new) => {
                visit_expr(&new.callee, used);
                if let Some(args) = &new.args {
                    for arg in args {
                        visit_expr(&arg.expr, used);
                    }
                }
            }
            Expr::Await(a) => {
                visit_expr(&a.arg, used);
            }
            Expr::Paren(p) => {
                visit_expr(&p.expr, used);
            }
            Expr::Unary(u) => {
                visit_expr(&u.arg, used);
            }
            Expr::Update(u) => {
                visit_expr(&u.arg, used);
            }
            Expr::Seq(s) => {
                for expr in &s.exprs {
                    visit_expr(expr, used);
                }
            }
            Expr::Tpl(tpl) => {
                for expr in &tpl.exprs {
                    visit_expr(expr, used);
                }
            }
            Expr::TaggedTpl(tpl) => {
                visit_expr(&tpl.tag, used);
                for expr in &tpl.tpl.exprs {
                    visit_expr(expr, used);
                }
            }
            Expr::Yield(y) => {
                if let Some(arg) = &y.arg {
                    visit_expr(arg, used);
                }
            }
            Expr::OptChain(opt) => {
                match &*opt.base {
                    OptChainBase::Member(member) => {
                        visit_expr(&member.obj, used);
                    }
                    OptChainBase::Call(call) => {
                        visit_expr(&call.callee, used);
                        for arg in &call.args {
                            visit_expr(&arg.expr, used);
                        }
                    }
                }
            }
            Expr::TsAs(as_expr) => {
                visit_expr(&as_expr.expr, used);
            }
            Expr::TsTypeAssertion(ta) => {
                visit_expr(&ta.expr, used);
            }
            Expr::TsNonNull(nn) => {
                visit_expr(&nn.expr, used);
            }
            _ => {}
        }
    }

    fn visit_block_stmt_or_expr(body: &BlockStmtOrExpr, used: &mut HashSet<String>) {
        match body {
            BlockStmtOrExpr::BlockStmt(block) => {
                visit_block_stmt(block, used);
            }
            BlockStmtOrExpr::Expr(expr) => {
                visit_expr(expr, used);
            }
        }
    }

    fn visit_block_stmt(block: &BlockStmt, used: &mut HashSet<String>) {
        for stmt in &block.stmts {
            visit_stmt(stmt, used);
        }
    }

    fn visit_stmt(stmt: &Stmt, used: &mut HashSet<String>) {
        match stmt {
            Stmt::Expr(expr) => {
                visit_expr(&expr.expr, used);
            }
            Stmt::Return(ret) => {
                if let Some(arg) = &ret.arg {
                    visit_expr(arg, used);
                }
            }
            Stmt::If(if_stmt) => {
                visit_expr(&if_stmt.test, used);
                visit_stmt(&if_stmt.cons, used);
                if let Some(alt) = &if_stmt.alt {
                    visit_stmt(alt, used);
                }
            }
            Stmt::Block(block) => {
                visit_block_stmt(block, used);
            }
            Stmt::While(w) => {
                visit_expr(&w.test, used);
                visit_stmt(&w.body, used);
            }
            Stmt::For(f) => {
                if let Some(VarDeclOrExpr::Expr(expr)) = &f.init {
                    visit_expr(expr, used);
                }
                if let Some(test) = &f.test {
                    visit_expr(test, used);
                }
                if let Some(update) = &f.update {
                    visit_expr(update, used);
                }
                visit_stmt(&f.body, used);
            }
            Stmt::ForIn(f) => {
                visit_expr(&f.right, used);
                visit_stmt(&f.body, used);
            }
            Stmt::ForOf(f) => {
                visit_expr(&f.right, used);
                visit_stmt(&f.body, used);
            }
            Stmt::Switch(s) => {
                visit_expr(&s.discriminant, used);
                for case in &s.cases {
                    if let Some(test) = &case.test {
                        visit_expr(test, used);
                    }
                    for stmt in &case.cons {
                        visit_stmt(stmt, used);
                    }
                }
            }
            Stmt::Throw(t) => {
                visit_expr(&t.arg, used);
            }
            Stmt::Try(t) => {
                visit_block_stmt(&t.block, used);
                if let Some(handler) = &t.handler {
                    visit_block_stmt(&handler.body, used);
                }
                if let Some(finalizer) = &t.finalizer {
                    visit_block_stmt(finalizer, used);
                }
            }
            Stmt::Decl(decl) => match decl {
                Decl::Var(var) => {
                    for decl in &var.decls {
                        if let Some(init) = &decl.init {
                            visit_expr(init, used);
                        }
                    }
                }
                Decl::Fn(f) => {
                    if let Some(body) = &f.function.body {
                        visit_block_stmt(body, used);
                    }
                }
                Decl::Class(c) => {
                    for member in &c.class.body {
                        if let ClassMember::Method(method) = member {
                            if let Some(body) = &method.function.body {
                                visit_block_stmt(body, used);
                            }
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    for item in &module.body {
        match item {
            ModuleItem::Stmt(stmt) => {
                visit_stmt(stmt, &mut info.used_identifiers);
            }
            ModuleItem::ModuleDecl(decl) => {
                match decl {
                    ModuleDecl::ExportDecl(export) => match &export.decl {
                        Decl::Fn(f) => {
                            if let Some(body) = &f.function.body {
                                visit_block_stmt(body, &mut info.used_identifiers);
                            }
                        }
                        Decl::Var(var) => {
                            for decl in &var.decls {
                                if let Some(init) = &decl.init {
                                    visit_expr(init, &mut info.used_identifiers);
                                }
                            }
                        }
                        Decl::Class(c) => {
                            for member in &c.class.body {
                                if let ClassMember::Method(method) = member {
                                    if let Some(body) = &method.function.body {
                                        visit_block_stmt(body, &mut info.used_identifiers);
                                    }
                                }
                            }
                        }
                        _ => {}
                    },
                    ModuleDecl::ExportDefaultDecl(export) => match &export.decl {
                        DefaultDecl::Fn(f) => {
                            if let Some(body) = &f.function.body {
                                visit_block_stmt(body, &mut info.used_identifiers);
                            }
                        }
                        DefaultDecl::Class(c) => {
                            for member in &c.class.body {
                                if let ClassMember::Method(method) = member {
                                    if let Some(body) = &method.function.body {
                                        visit_block_stmt(body, &mut info.used_identifiers);
                                    }
                                }
                            }
                        }
                        _ => {}
                    },
                    ModuleDecl::ExportDefaultExpr(export) => {
                        visit_expr(&export.expr, &mut info.used_identifiers);
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Resolve an import path to a file
fn resolve_import(from: &Path, import_path: &str, files: &[PathBuf]) -> Option<PathBuf> {
    // Skip external packages
    if !import_path.starts_with('.') && !import_path.starts_with('/') {
        return None;
    }

    let parent = from.parent()?;
    let mut target = parent.join(import_path);

    // Try with various extensions
    let extensions = ["", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".mts", "/index.ts", "/index.tsx", "/index.js", "/index.jsx"];

    for ext in extensions {
        let candidate = if ext.is_empty() {
            target.clone()
        } else {
            PathBuf::from(format!("{}{}", target.display(), ext))
        };

        if let Ok(canonical) = candidate.canonicalize() {
            if files.contains(&canonical) {
                return Some(canonical);
            }
        }
    }

    None
}

/// Analyze a single file for dead imports
fn analyze_file(path: &Path, graph: &ProjectGraph, _config: &Config) -> Result<Vec<DeadCodeItem>> {
    let mut items = Vec::new();

    let info = match graph.files.get(path) {
        Some(info) => info,
        None => return Ok(items),
    };

    // Check for dead imports (imports that are never used in this file)
    for import in &info.imports {
        for spec in &import.specifiers {
            if !info.used_identifiers.contains(&spec.local) {
                items.push(DeadCodeItem {
                    file: path.to_string_lossy().to_string(),
                    line: import.line,
                    column: import.column,
                    symbol: spec.local.clone(),
                    kind: DeadCodeKind::DeadImport,
                    message: format!("Import '{}' is never used", spec.local),
                    span: Some(import.span),
                });
            }
        }
    }

    Ok(items)
}

/// Find unused exports across the project
fn find_unused_exports(
    graph: &ProjectGraph,
    files: &[PathBuf],
    config: &Config,
) -> Vec<DeadCodeItem> {
    let mut items = Vec::new();

    for (path, info) in &graph.files {
        // Skip entry points
        if config.is_entry_point(path) {
            continue;
        }

        for (export_name, export_info) in &info.exports {
            // Skip re-exports (they're just passing through)
            if export_info.is_reexport {
                continue;
            }

            // Skip wildcard exports
            if export_name == "*" {
                continue;
            }

            // Check if this export is imported anywhere
            let key = (path.clone(), export_name.clone());
            let is_used = graph.import_usage.get(&key).map_or(false, |importers| !importers.is_empty());

            if !is_used {
                items.push(DeadCodeItem {
                    file: path.to_string_lossy().to_string(),
                    line: export_info.line,
                    column: export_info.column,
                    symbol: export_name.clone(),
                    kind: DeadCodeKind::UnusedExport,
                    message: format!(
                        "Export '{}' is never imported by any other file",
                        export_name
                    ),
                    span: Some(export_info.span),
                });
            }
        }
    }

    items
}
