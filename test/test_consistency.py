import unittest

from test_base import simple_ontology
from pywhelk import create_reasoner
from pyhornedowl.model import SubClassOf


class ConsistencyTestCase(unittest.TestCase):
    def test_consistency(self):
        o = simple_ontology()
        
        r = create_reasoner(o)
        
        # Check if the ontology is consistent
        self.assertTrue(r.is_consistent(), "The ontology should be consistent.")
        
    def test_simple_inconsistency(self):
        o = simple_ontology()
        o.add_axiom(SubClassOf(o.class_("owl:Thing"), o.class_("owl:Nothing")))
        
        r = create_reasoner(o)
        
        # Check if the ontology is consistent
        self.assertFalse(r.is_consistent(), "The ontology should be inconsistent.")
        
    def test_inconsistency(self):
        o = simple_ontology()
        o.add_axiom(SubClassOf(o.class_("owl:Thing"), o.class_(":C")))
        o.add_axiom(SubClassOf(o.class_(":C"), o.class_("owl:Nothing")))
        
        r = create_reasoner(o)
        
        # Check if the ontology is consistent
        self.assertFalse(r.is_consistent(), "The ontology should be inconsistent.")