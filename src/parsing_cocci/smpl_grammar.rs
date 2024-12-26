pub type ModType = (String, Vec<usize>); // usize are the indices where there are ellipses
pub type RuleInfo<'a> = &'a str; //rulename as of now
pub type RuleType<'a> = (RuleInfo<'a>, Metavars<'a>, Vec<DisjElems>, bool, usize);
pub type Metavar<'a> = (&'a str, Vec<&'a str>);
pub type Metavars<'a> = Vec<Metavar<'a>>;

/// A Mod is a string of contiguous characters that dont have any disjunction in them
/// A DisjBranches element contains vector of posisble branches
/// Each branch is made up of a vector of DisjElems which mean that there can be
/// mods followed by other disjs and then more mods
/// It is enforced during parsing that no mod are next to each other
#[derive(Debug, Eq)]
pub enum DisjElems {
    Mod(ModType),
    DisjBranches(Vec<DisjElems>),
}

impl PartialEq for DisjElems {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Mod((l00, l01)), Self::Mod((r00, r01))) => l00.trim() == r00.trim() && l01 == r01,
            (Self::DisjBranches(l0), Self::DisjBranches(r0)) => l0 == r0,
            _ => false,
        }
    }
}

impl DisjElems {
    pub fn is_mod(&self) -> bool {
        match self {
            DisjElems::Mod(_) => true,
            DisjElems::DisjBranches(_vec) => false,
        }
    }

    pub fn as_mod(self) -> ModType {
        assert!(self.is_mod());

        match self {
            DisjElems::Mod(mods) => {
                return mods;
            },
            DisjElems::DisjBranches(_vec) => panic!("should not be possible")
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

pub fn make_metavar<'a>(t: &'a str, def: Vec<&'a str>) -> Metavar<'a> {
    return (t, def);
}

pub fn add_metavar<'a>(mut mvars: Metavars<'a>, t: &'a str, def: Vec<&'a str>) -> Metavars<'a> {
    mvars.push((t, def));
    return mvars;
}

