use horned_owl::model::{
    AnnotatedComponent, ArcAnnotatedComponent, ArcStr, Class, ClassExpression, Component, MutableOntology, SubClassOf
};
use horned_owl::ontology::indexed::OntologyIndex;
use horned_owl::ontology::set::SetOntology;
use horned_owl::{model as ho, vocab};

use pyhornedowlreasoner::{export_py_reasoner, PyReasoner, Reasoner, ReasonerError};
use whelk::whelk::owl::translate_ontology;
use whelk::whelk::reasoner::{assert, ReasonerState};

pub struct PyWhelkReasoner {
    state: ReasonerState,
    ontology: SetOntology<ArcStr>,
    pending_insert: Vec<ArcAnnotatedComponent>,
    pending_remove: Vec<AnnotatedComponent<ArcStr>>,
}

export_py_reasoner!(PyWhelkReasoner);

impl PyReasoner for PyWhelkReasoner {
    fn create_reasoner(ontology: SetOntology<ArcStr>) -> Self {
        let translated = translate_ontology(&ontology);
        PyWhelkReasoner {
            state: assert(&translated),
            ontology,
            pending_insert: Vec::new(),
            pending_remove: Vec::new(),
        }
    }
}

impl OntologyIndex<ArcStr, ArcAnnotatedComponent> for PyWhelkReasoner {
    fn index_insert(&mut self, cmp: ArcAnnotatedComponent) -> bool {
        self.pending_insert.push(cmp);
        false
    }

    fn index_remove(&mut self, cmp: &AnnotatedComponent<ArcStr>) -> bool {
        // Queue the removal so flush() drops it from the ontology before
        // re-asserting. Without this, remove_axiom() + flush() was a no-op:
        // the removed axiom kept being reported as entailed.
        self.pending_remove.push(cmp.clone());
        false
    }
}

impl Reasoner<ArcStr, ArcAnnotatedComponent> for PyWhelkReasoner {
    fn get_name(&self) -> String {
        "PyWhelk".to_string()
    }

    fn flush(&mut self) -> Result<(), ReasonerError> {
        let pending_inserts = std::mem::take(&mut self.pending_insert);
        for c in pending_inserts {
            self.ontology.insert(c.as_ref().clone());
        }
        let pending_removes = std::mem::take(&mut self.pending_remove);
        for c in pending_removes {
            self.ontology.remove(&c);
        }
        let translated = translate_ontology(&self.ontology);
        self.state = assert(&translated);
        Ok(())
    }

    fn inferred_axioms(&self) -> Box<dyn Iterator<Item = Component<ArcStr>>> {
        let build = ho::Build::<ArcStr>::new();
        let subsumptions: Vec<(String, String)> = self
            .state
            .named_subsumptions()
            .into_iter()
            .map(|(sub, sup)| (sub.to_string(), sup.to_string()))
            .collect();

        Box::new(subsumptions.into_iter().map(move |(sub, sup)| {
            let sub: ClassExpression<ArcStr> = build.class(sub.as_str()).into();
            let sup: ClassExpression<ArcStr> = build.class(sup.as_str()).into();
            Component::SubClassOf(SubClassOf { sub, sup })
        }))
    }

    fn is_consistent(&self) -> Result<bool, ReasonerError> {
        let build = ho::Build::<ArcStr>::new();
        self.is_entailed(&Component::SubClassOf(SubClassOf {
            sub: build.class(vocab::OWL::Thing.as_ref()).into(),
            sup: build.class(vocab::OWL::Nothing.as_ref()).into(),
        }))
        .map(|r| !r)
    }

    fn is_entailed(&self, cmp: &Component<ArcStr>) -> Result<bool, ReasonerError> {
        match cmp {
            Component::SubClassOf(SubClassOf {
                sub: ClassExpression::Class(sub),
                sup: ClassExpression::Class(sup),
            }) => {
                let sub_str = sub.0.as_ref();
                let sup_str = sup.0.as_ref();
                Ok(self
                    .state
                    .named_subsumptions()
                    .iter()
                    .any(|(b, p)| *b == sub_str && *p == sup_str))
            }
            c => Err(ReasonerError::Other(format!(
                "Cannot check entailment for component {:?}",
                c
            ))),
        }
    }

    fn get_subclasses<'a>(
        &'a self,
        cmp: &'a ClassExpression<ArcStr>,
    ) -> Result<Box<dyn Iterator<Item = Class<ArcStr>> + 'a>, ReasonerError> {
        let build = ho::Build::<ArcStr>::new();

        match cmp {
            ClassExpression::Class(c) => {
                let c_str = c.0.as_ref().to_string();
                let subsumptions = self.state.named_subsumptions();
                Ok(Box::new(subsumptions.into_iter().filter_map(
                    move |(sub, sup)| {
                        if sup == c_str.as_str() {
                            Some(build.class(sub).into())
                        } else {
                            None
                        }
                    },
                )))
            }
            _ => Err(ReasonerError::Other(format!(
                "Cannot get subclasses for component {:?}",
                cmp
            ))),
        }
    }
}

mod tests {
    use super::*;
    use horned_owl::model::{Annotation, AnnotationAssertion, AnnotationSubject, AnnotationValue, Build, Literal};
    use horned_owl::model::{SubClassOf, DeclareClass};

    fn get_ontology() -> (SetOntology<ArcStr>, Build<ArcStr>) {
        let build = Build::<ArcStr>::new();
        let mut ontology = SetOntology::new();
        ontology.insert(DeclareClass(build.class("https://example.com/A")));
        ontology.insert(DeclareClass(build.class("https://example.com/B")));
        ontology.insert(DeclareClass(build.class("https://example.com/C")));
        ontology.insert(DeclareClass(build.class("https://example.com/D")));
        ontology.insert(SubClassOf {
            sub: build.class("https://example.com/B").into(),
            sup: build.class("https://example.com/A").into(),
        });
        ontology.insert(SubClassOf {
            sub: build.class("https://example.com/D").into(),
            sup: build.class("https://example.com/B").into(),
        });
        ontology.insert(AnnotationAssertion{
            subject: AnnotationSubject::IRI(build.iri("https://example.com/A")),
            ann: Annotation {
                ap: build.annotation_property(vocab::RDFS::Label.to_string()),
                av: AnnotationValue::Literal(Literal::Simple { literal: "ClassA".to_string() }),
            }.into(),
        });
        ontology.insert(AnnotationAssertion{
            subject: AnnotationSubject::IRI(build.iri("https://example.com/B")),
            ann: Annotation {
                ap: build.annotation_property(vocab::RDFS::Label.to_string()),
                av: AnnotationValue::Literal(Literal::Simple { literal: "ClassB".to_string() }),
            }.into(),
        });

        (ontology, build)
    }

    #[test]
    fn test_simple_infer() {
        let (ontology, build) = get_ontology();

        let mut reasoner = PyWhelkReasoner::create_reasoner(ontology);
        reasoner.flush().unwrap();

        let mut expected: Vec<Class<ArcStr>> = vec![
            build.class("https://example.com/A").into(),    
            build.class("https://example.com/B").into(),
            build.class("https://example.com/D").into(),
            build.class(vocab::OWL::Nothing.to_string()).into(),
        ];

        let mut actual = reasoner.get_subclasses(&build.class("https://example.com/A").into()).unwrap().collect::<Vec<_>>();

        expected.sort();
        actual.sort();

        assert_eq!(expected, actual);
    }

    // Regression: removing an axiom and flushing must actually retract the
    // inference. Before the fix, index_remove was a no-op so the retracted
    // subsumption kept being entailed after flush().
    #[test]
    fn test_remove_after_flush() {
        let (ontology, build) = get_ontology();

        let mut reasoner = PyWhelkReasoner::create_reasoner(ontology);
        reasoner.flush().unwrap();

        // D ⊑ B ⊑ A, so D ⊑ A is entailed initially.
        let d_sub_a = Component::SubClassOf(SubClassOf {
            sub: build.class("https://example.com/D").into(),
            sup: build.class("https://example.com/A").into(),
        });
        assert!(reasoner.is_entailed(&d_sub_a).unwrap());

        // Retract D ⊑ B, then re-flush: D ⊑ A must no longer be entailed.
        let removed: AnnotatedComponent<ArcStr> = Component::SubClassOf(SubClassOf {
            sub: build.class("https://example.com/D").into(),
            sup: build.class("https://example.com/B").into(),
        })
        .into();
        reasoner.index_remove(&removed);
        reasoner.flush().unwrap();

        assert!(!reasoner.is_entailed(&d_sub_a).unwrap());
    }
}
