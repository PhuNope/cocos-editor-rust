use cocos_editor_rs::application::ports::SemanticMetadataSource;
use cocos_editor_rs::domain::semantic::{ReferenceConstraint, SemanticDocument, SemanticIndex, SemanticSchema};
use cocos_editor_rs::infrastructure::semantic_metadata::JsonSemanticMetadataSource;
use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};

const ATTACK: &str = "if_11111111-1111-4111-8111-111111111111";
const OTHER: &str = "if_22222222-2222-4222-8222-222222222222";

fn class(id: &str, category: &str, serializable: bool, eligible: bool, abstract_class: bool) -> Value {
    json!({
        "classId":id, "name":id, "file":"assets/game.ts",
        "abstract":abstract_class, "category":category,
        "serializable":serializable, "managedEligible":eligible,
        "baseClassIds":[], "interfaces":[], "fields":[]
    })
}

fn document() -> Value {
    let mut base = class("Base", "plain", true, false, true);
    base["interfaces"] = json!([ATTACK]);
    let mut attack = class("Attack", "plain", true, true, false);
    attack["baseClassIds"] = json!(["Base"]);
    attack["interfaces"] = json!([ATTACK]);
    attack["fields"] = json!([{"name":"power","schema":{"kind":"number","nullable":false}}]);
    let mut other = class("Other", "plain", true, true, false);
    other["interfaces"] = json!([OTHER]);
    let mut component = class("Player", "component", false, false, false);
    component["interfaces"] = json!([ATTACK]);
    let mut host = class("Enemy", "component", false, false, false);
    host["fields"] = json!([
        {"name":"primary","schema":{"kind":"managed-reference","interfaceId":ATTACK,"nullable":true}},
        {"name":"stats","schema":{"kind":"record","key":{"kind":"string"},"partial":false,"value":{"kind":"array","element":{"kind":"object","classId":"Attack"}}}},
        {"name":"weights","schema":{"kind":"map","key":{"kind":"managed-reference","classId":"Base","nullable":false},"value":{"kind":"external-reference","referenceKind":"asset","classId":"cc.SpriteFrame","nullable":true}}},
        {"name":"mixed","schema":{"kind":"map","key":{"kind":"literal-keys","values":[1,"1"]},"value":{"kind":"boolean"}}}
    ]);
    json!({
        "version":3, "typescript":"5.8.3", "bindingReady":true, "warnings":[],
        "ids":{"assets/attack.ts#IAttack":ATTACK,"assets/other.ts#IAttack":OTHER},
        "interfaces":[
            {"id":ATTACK,"key":"assets/attack.ts#IAttack","name":"IAttack"},
            {"id":OTHER,"key":"assets/other.ts#IAttack","name":"IAttack"}
        ],
        "classes":[base,attack,other,component,host]
    })
}

fn parse(value: Value) -> Result<SemanticIndex, String> {
    let wire: SemanticDocument = serde_json::from_value(value).map_err(|e| e.to_string())?;
    SemanticIndex::try_from(wire)
}

#[test]
fn typed_recursive_schema_and_candidate_queries() {
    let index = parse(document()).unwrap();
    assert!(index.binding_ready());
    assert_eq!(index.classes().count(), 5);
    let host = index.class("Enemy").unwrap();
    let primary = &host.fields[0].schema;
    assert_eq!(primary.constraint(), Some(ReferenceConstraint::Interface(ATTACK)));
    let ids = |constraint| index.managed_candidates(constraint).iter().map(|c| c.class_id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(primary.constraint().unwrap()), vec!["Attack"]);
    assert_eq!(ids(ReferenceConstraint::Class("Base")), vec!["Attack"]);
    assert_eq!(ids(ReferenceConstraint::Interface(OTHER)), vec!["Other"]);
    assert!(ids(ReferenceConstraint::Interface("unknown")).is_empty());
    assert!(matches!(&host.fields[2].schema, SemanticSchema::Map { .. }));
    assert_eq!(index.interface(ATTACK).unwrap().name, index.interface(OTHER).unwrap().name);
}

#[test]
fn discovery_warnings_preserved_but_binding_ready_rejects_warnings() {
    let mut value = document();
    value["warnings"] = json!(["explicit decorator skipped"]);
    assert!(parse(value.clone()).is_err());
    value.as_object_mut().unwrap().remove("bindingReady");
    let index = parse(value).unwrap();
    assert!(!index.binding_ready());
    assert_eq!(index.warnings(), &["explicit decorator skipped"]);
}

#[test]
fn invalid_identity_and_class_relations_rejected() {
    let mut d = document(); d["version"] = json!(4);
    assert!(parse(d).is_err());
    let mut d = document(); d["classes"][1]["file"] = json!("../outside.ts");
    assert!(parse(d).is_err());
    let mut d = document(); d["classes"][1]["interfaces"] = json!(["unknown"]);
    assert!(parse(d).is_err());
    let mut d = document(); d["classes"][0]["baseClassIds"] = json!(["Attack"]);
    assert!(parse(d).is_err());
    let mut d = document(); d["classes"][0]["managedEligible"] = json!(true);
    assert!(parse(d).is_err());
    let mut d = document(); d["classes"][2]["classId"] = json!("Attack");
    assert!(parse(d).is_err());
    let mut d = document(); d["ids"]["assets/other.ts#IAttack"] = json!(ATTACK);
    assert!(parse(d).is_err());
}

#[test]
fn invalid_recursive_keys_and_constraints_rejected() {
    for rule in [
        json!({"kind":"map","key":{"kind":"string","nullable":true},"value":{"kind":"number"}}),
        json!({"kind":"map","key":{"kind":"object","classId":"Attack"},"value":{"kind":"number"}}),
        json!({"kind":"record","key":{"kind":"literal-keys","values":["__proto__"]},"value":{"kind":"number"},"partial":true}),
        json!({"kind":"map","key":{"kind":"literal-keys","values":[0,-0.0]},"value":{"kind":"number"}}),
        json!({"kind":"managed-reference","classId":"Base","interfaceId":ATTACK}),
        json!({"kind":"object","classId":"Base"}),
        json!({"kind":"external-reference","referenceKind":"node","classId":"cc.SpriteFrame"}),
        json!({"kind":"number","unexpected":true}),
    ] {
        let mut d = document(); d["classes"][4]["fields"][0]["schema"] = rule;
        assert!(parse(d).is_err());
    }
}

static NEXT: AtomicU64 = AtomicU64::new(0);
struct TempFile(PathBuf);
impl Drop for TempFile { fn drop(&mut self) { let _ = fs::remove_file(&self.0); } }
impl TempFile {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("cocos-semantic-{}-{}.json", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))))
    }
}

#[test]
fn file_adapter_reads_validated_snapshot_and_rejects_invalid_or_oversized_data() {
    let temp = TempFile::new();
    let source = JsonSemanticMetadataSource::new(&temp.0);
    fs::write(&temp.0, serde_json::to_vec(&document()).unwrap()).unwrap();
    assert!(source.load().unwrap().binding_ready());
    fs::write(&temp.0, b"{").unwrap();
    assert!(source.load().is_err());
    fs::File::create(&temp.0).unwrap().set_len(8 * 1024 * 1024 + 1).unwrap();
    assert!(source.load().unwrap_err().contains("exceeds 8 MiB"));
}

/// Run explicitly after the producer's end-to-end fixture has succeeded.
#[test]
#[ignore = "requires fresh COCOS_SEMANTIC_FIXTURE from TypeScript generator"]
fn producer_generated_metadata() {
    let path = std::env::var_os("COCOS_SEMANTIC_FIXTURE").expect("missing fresh producer fixture");
    let index = JsonSemanticMetadataSource::new(PathBuf::from(path)).load().expect("valid strict metadata");
    assert!(index.binding_ready());
    assert_eq!(index.classes().count(), 5);
    let enemy = index.class("Enemy").expect("Enemy host");
    let primary = enemy.fields.iter().find(|f| f.name == "primary").expect("inherited primary");
    let constraint = primary.schema.constraint().expect("interface constraint");
    let candidates = index.managed_candidates(constraint);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].class_id, "Attack");
    assert_eq!(candidates[0].fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), vec!["power", "speed"]);
    assert!(enemy.fields.iter().any(|f| f.name == "stats" && matches!(&f.schema, SemanticSchema::Record { .. })));
    assert!(enemy.fields.iter().any(|f| f.name == "weights" && matches!(&f.schema, SemanticSchema::Map { .. })));
}
