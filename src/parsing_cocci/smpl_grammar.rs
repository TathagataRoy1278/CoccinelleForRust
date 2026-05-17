use crate::debugcocci;

pub type ModType = (String, Vec<Dots>); // usize are the indices where there are ellipses
pub type RuleInfo<'a> = &'a str; //rulename as of now
pub type RuleType<'a> = (RuleInfo<'a>, Metavars<'a>, PatchBody, &'a str, usize); //DisjBranch  because the rop level patch can be thought of as one branch
pub type RuleNameType<'a> = (&'a str, bool);
pub type Metavar<'a> = (&'a str, Vec<(&'a str, &'a str, &'a str)>); // MetavarType, (Parent rule, mvarname, mvar alias) The alias is only used for scripts
pub type Metavars<'a> = Vec<Metavar<'a>>;
pub type DisjBranch = (Option<usize>, Vec<DisjElem>);

#[derive(Debug)]
pub enum PatchBody {
    DisjBranch(DisjBranch),
    Python(String),
}

impl PatchBody {}

impl Into<DisjBranch> for PatchBody {
    fn into(self) -> DisjBranch {
        match self {
            PatchBody::DisjBranch(branch) => return branch,
            PatchBody::Python(_) => panic!("Cannot convert Python code into DisjBranch"),
        }
    }
}

impl Into<String> for PatchBody {
    fn into(self) -> String {
        match self {
            PatchBody::Python(code) => return code,
            PatchBody::DisjBranch(_) => panic!("Cannot convert Disjbranch into Python code"),
        }
    }
}

impl From<String> for PatchBody {
    fn from(code: String) -> Self {
        return PatchBody::Python(code);
    }
}

impl From<DisjBranch> for PatchBody {
    fn from(disjbranch: DisjBranch) -> Self {
        return PatchBody::DisjBranch(disjbranch);
    }
}
/// A Mod is a string of contiguous characters that dont have any disjunction in them
/// A DisjBranches element contains vector of posisble branches
/// Each branch is made up of a vector of DisjElems which mean that there can be
/// mods followed by other disjs and then more mods
/// It is enforced during parsing that no mod are next to each other
/// UnanchoredElem contains a list of DisjElems(Mods or Disjs) which had been
/// sorrounded by L/RBLOCKDOT s
#[derive(Debug, Eq)]
pub enum DisjElem {
    UnanchoredElem(Vec<DisjElem>),
    Mod(ModType),
    Disj(Option<usize>, Vec<DisjBranch>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dots {
    Dots(usize),  // Normal Dots
    MDots(usize), // Minus Dots
    CDots(usize), // Comma Dots
}

impl Dots {
    pub fn update(&mut self, inc: usize) {
        match self {
            Dots::Dots(index) | Dots::MDots(index) | Dots::CDots(index) => {
                *index += inc;
            }
        }
    }

    //clen is the index of the end of the line where it ispresent
    pub fn update_neg(&mut self, inc1: usize, inc2: usize, clen: usize) -> usize {
        match self {
            Dots::Dots(index) | Dots::MDots(index) | Dots::CDots(index) => {
                if *index > clen {
                    debugcocci!(
                        "reducing index from {} to {:?}",
                        index,
                        index.checked_sub(inc1 + inc2)
                    );

                    *index = index
                        .checked_sub(inc1 + inc2)
                        .expect("Subtraction error while adjusting disjunction indices.");
                    return inc1 + inc2;
                } else {
                    debugcocci!("reducing index from {} to {:?}", index, index.checked_sub(inc1));

                    *index = index
                        .checked_sub(inc1)
                        .expect("Subtraction error while adjusting disjunction indices.");
                    return inc1;
                }
            }
        }
    }

    pub fn get_index(&self) -> usize {
        match self {
            Dots::Dots(index) | Dots::MDots(index) | Dots::CDots(index) => *index,
        }
    }
}

impl PartialEq for DisjElem {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Mod((l00, l01)), Self::Mod((r00, r01))) => l00.trim() == r00.trim() && l01 == r01,
            (Self::Disj(_, l0), Self::Disj(_, r0)) => l0 == r0,
            _ => false,
        }
    }
}

impl<'a> DisjElem {
    pub fn is_disj(&self) -> bool {
        match self {
            DisjElem::Mod(_) | DisjElem::UnanchoredElem(_) => false,
            DisjElem::Disj(_, _vec) => true,
        }
    }

    pub fn is_mod(&self) -> bool {
        match self {
            DisjElem::Mod(_) => true,
            DisjElem::Disj(_, _) | DisjElem::UnanchoredElem(_) => false,
        }
    }

    pub fn is_unanchored(&self) -> bool {
        match self {
            DisjElem::Mod(_) | DisjElem::Disj(_, _) => false,
            DisjElem::UnanchoredElem(_) => true,
        }
    }


    pub fn as_unanchored_mut(&mut self) -> &mut Vec<DisjElem> {
        match self {
            DisjElem::Mod(_) | DisjElem::Disj(_, _) => panic!("no lmao"),
            DisjElem::UnanchoredElem(vecs) => vecs,
        }
    }


    pub fn set_dno(&mut self, dno: usize) {
        assert!(self.is_disj());

        match self {
            DisjElem::Mod(_) | DisjElem::UnanchoredElem(_) => {
                panic!("Cannot set DisjId for Mod or UnanchoredElem.")
            }
            DisjElem::Disj(pdno, _) => *pdno = Some(dno),
        }
    }

    pub fn as_disj_mut(&'a mut self) -> &'a mut Vec<(Option<usize>, Vec<DisjElem>)> {
        assert!(self.is_disj());

        match self {
            DisjElem::Mod(_) | DisjElem::UnanchoredElem(_) => {
                panic!("Trying to extract disj from Mod or UnanchoredElem.")
            }
            DisjElem::Disj(_, d_elems) => d_elems,
        }
    }

    pub fn as_mod(&self) -> ModType {
        assert!(self.is_mod());

        match self {
            DisjElem::Mod(mods) => {
                return mods.clone();
            }
            DisjElem::Disj(_, _) | DisjElem::UnanchoredElem(_) => panic!("should not be possible"),
        }
    }

    pub fn into_mod(self) -> ModType {
        assert!(self.is_mod());

        match self {
            DisjElem::Mod(mods) => {
                return mods;
            }
            DisjElem::Disj(_, _) | DisjElem::UnanchoredElem(_) => panic!("should not be possible"),
        }
    }
}

// impl DisjElems {
//     fn add_elem(&mut self, elem: DisjElems) {
//         match (self, elem) {
//             (DisjElems::Mod(_), DisjElems::Mod(_)) => panic!("Not possible"),
//             (DisjElems::Mod(_), DisjElems::DisjBranches(vec)) => todo!(),
//             (DisjElems::DisjBranches(vec), DisjElems::Mod(_)) => todo!(),
//             (DisjElems::DisjBranches(vec), DisjElems::DisjBranches(vec)) => todo!(),
//         }
//     }
// }

pub fn make_metavar_inherited<'a>(def: (&'a str, &'a str, &'a str)) -> Metavar<'a> {
    return ("expression", vec![def]);
}

pub fn add_metavar_inherited<'a>(mut mvars: Metavars<'a>, def: (&'a str, &'a str, &'a str)) -> Metavars<'a> {
    mvars.push(("expression", vec![def]));
    return mvars;
}

pub fn make_metavar<'a>(t: &'a str, def: Vec<(&'a str, &'a str, &'a str)>) -> Metavar<'a> {
    return (t, def);
}

pub fn add_metavar<'a>(
    mut mvars: Metavars<'a>,
    t: &'a str,
    def: Vec<(&'a str, &'a str, &'a str)>,
) -> Metavars<'a> {
    mvars.push((t, def));
    return mvars;
}
