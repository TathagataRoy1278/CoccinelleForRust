#![allow(unused)]
use itertools::Itertools;
use ra_hir::DisplayTarget;
use ra_hir_ty::display::HirDisplay;
use ra_ide::{AnalysisHost, Semantics};
use ra_ide_db::{base_db::SourceDatabase, RootDatabase};
use ra_load_cargo::{load_workspace, LoadCargoConfig, ProcMacroServerChoice};
use ra_paths::AbsPathBuf;
use ra_project_model::{CargoConfig, ProjectManifest, ProjectWorkspace, RustLibSource};
use ra_syntax::{ast, AstNode, SyntaxNode};
use ra_vfs::Vfs;
use std::path::{Path, PathBuf};

use crate::commons::{info::EDITION, util::workrnode};

use super::ast_rs::Rnode;

pub fn gettypedb(targetpath: &str) -> (RootDatabase, Vfs) {
    let root = PathBuf::from(targetpath);
    let path_buf = &AbsPathBuf::assert_utf8(root);
    let manifest = ProjectManifest::discover_single(path_buf).unwrap();

    let cargo_config = CargoConfig {
        sysroot: Some(RustLibSource::Discover),
        all_targets: true,
        ..Default::default()
    };

    let workspace = ProjectWorkspace::load(manifest, &cargo_config, &|_| {}).unwrap();

    // 4. Prepare how to load build-script outputs and proc-macros
    let load_cargo_cfg = LoadCargoConfig {
        load_out_dirs_from_check: true,
        with_proc_macro_server: ProcMacroServerChoice::Sysroot,
        prefill_caches: false,
    };

    let (db, vfs, _proc_macro) = load_workspace(workspace, &cargo_config.extra_env, &load_cargo_cfg).unwrap();

    return (db, vfs);
    //let semantics = &mut Semantics::new(db);
}

pub fn set_types(
    rnode: &mut Rnode,
    semantics: &Semantics<'_, RootDatabase>,
    db: &RootDatabase,
    krate: ra_ide::Crate,
) {
    workrnode(rnode, &mut |node| {
        //Checking if the node is an expression and if it is an expression
        //Then getting its type
        if !node.isexpr() || node.astnode().is_none() {
            return true;
        }
        let displaytarget = DisplayTarget::from_crate(db, krate);

        let ty = ast::Expr::cast(node.astnode().unwrap().clone())
            .and_then(|ex| semantics.type_of_expr(&ex.into()))
            .map(|ex| ex.original);
        match ty {
            Some(ty) => match ty.as_adt() {
                //adt stads for A Data Type which can be
                //Struct, Enum or Union
                Some(adt) => {
                    //Custom Data Type
                    let namespace = adt
                        .module(semantics.db)
                        .path_to_root(semantics.db)
                        .into_iter()
                        .rev()
                        .flat_map(|it| it.name(db).map(|name| name.display(db, EDITION).to_string()))
                        .join("::");

                    let typename = adt
                        .ty(semantics.db)
                        .display(semantics.db, displaytarget)
                        .to_string();

                    // eprintln!("====Setting {} to {}", node.getstring(), typename);

                    if namespace == "" {
                        node.wrapper.set_type(Some(typename));
                    } else {
                        let tt = Some(format!("{}::{}", namespace, typename));
                        println!("Setting {} to {}", node.to_string(), tt.as_ref().unwrap());
                        node.wrapper.set_type(tt);
                    }
                }
                None => {
                    // I am asuming everything non-ADT does
                    // not have to be explicitly imported and is a part of the language
                    // Subject to change TODO

                    let typename = ty.display(semantics.db, displaytarget).to_string();
                    node.wrapper.set_type(Some(typename));
                }
            },
            None => {
                node.wrapper.set_type(None);
            }
        }

        //This is for debugging types
        node.wrapper.get_type().is_some_and(|x| {
            //println!("{} : {}", node.getunformatted(), x);
            true
        });

        true
    });
}
