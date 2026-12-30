//! A deliberately closed typed color/float IR for the managed Sprite Effect.
//! Graph text can never inject GLSL or names into the generated program.
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
use super::Color;

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Kind{Source,MainColor,Color,Float,Multiply,Add,Mix,Grayscale,Opacity,Subgraph}
impl Kind{
    pub const ALL:[Self;10]=[Self::Source,Self::MainColor,Self::Color,Self::Float,Self::Multiply,Self::Add,Self::Mix,Self::Grayscale,Self::Opacity,Self::Subgraph];
    pub fn inputs(self)->usize{match self{Self::Source|Self::MainColor|Self::Color|Self::Float=>0,Self::Grayscale|Self::Subgraph=>1,Self::Multiply|Self::Add|Self::Opacity=>2,Self::Mix=>3}}
    pub fn label(self)->&'static str{match self{Self::Source=>"Source RGB",Self::MainColor=>"Main Color",Self::Color=>"Color",Self::Float=>"Float",Self::Multiply=>"Multiply",Self::Add=>"Add",Self::Mix=>"Mix",Self::Grayscale=>"Grayscale",Self::Opacity=>"Opacity",Self::Subgraph=>"Subgraph"}}
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node{pub id:u16,pub position:[f32;2],pub kind:Kind,pub inputs:Vec<u16>,pub scalar:f64,pub color:Color,pub subgraph:String}
impl Node{pub fn new(id:u16,kind:Kind)->Self{Self{id,position:[20.+f32::from(id%4)*145.,20.+f32::from(id/4%4)*76.],kind,inputs:vec![0;kind.inputs()],scalar:0.5,color:Color::WHITE,subgraph:String::new()}}}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body{pub nodes:Vec<Node>,pub output:u16}
impl Default for Body{fn default()->Self{let mut m=Node::new(3,Kind::Multiply);m.inputs=vec![1,2];Self{nodes:vec![Node::new(1,Kind::Source),Node::new(2,Kind::MainColor),m],output:3}}}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graph{pub version:u8,pub body:Body,pub subgraphs:BTreeMap<String,Body>}
impl Default for Graph{fn default()->Self{Self{version:1,body:Body::default(),subgraphs:BTreeMap::new()}}}
#[derive(Clone,Copy,PartialEq,Eq)]enum Ty{Float,Color}
impl Ty{fn glsl(self)->&'static str{match self{Self::Float=>"float",Self::Color=>"vec4"}}}
fn number(n:f64)->String{format!("{n:.8}")}
fn name_ok(name:&str)->bool{!name.is_empty()&&name.len()<=32&&name.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_')}
impl Graph{
    pub fn compile(&self)->Result<String,String>{
        if self.version!=1||self.subgraphs.len()>8||self.body.nodes.len()+self.subgraphs.values().map(|s|s.nodes.len()).sum::<usize>()>128{return Err("Graph version/total node budget".into())}
        let mut code=String::new();let names:BTreeMap<_,_>=self.subgraphs.keys().enumerate().map(|(i,k)|(k.clone(),i)).collect();
        for (name,body) in &self.subgraphs{if !name_ok(name){return Err("Invalid subgraph name".into())}code.push_str(&compile_body(body,&BTreeMap::new(),&format!("sg{}",names[name]))?);}
        code.push_str(&compile_body(&self.body,&names,"frag")?);
        Ok(format!("CCEffect %{{\n{{\"techniques\":[{{\"passes\":[{{\"vert\":\"sprite-vs:vert\",\"frag\":\"generated:frag\"}}]}}]}}\n}}%\nCCProgram generated %{{\n// GD12 generated typed graph v1\n{code}}}%\n"))
    }
}
fn compile_body(body:&Body,subgraphs:&BTreeMap<String,usize>,function:&str)->Result<String,String>{
    if body.nodes.is_empty()||body.nodes.len()>64{return Err("Expected 1–64 nodes per graph".into())}
    let mut nodes=BTreeMap::new();
    for n in &body.nodes{
        if n.id==0||nodes.insert(n.id,n).is_some()||n.inputs.len()!=n.kind.inputs()||n.position.iter().any(|v|!v.is_finite()||v.abs()>10000.)||!(-16. ..=16.).contains(&n.scalar){return Err(format!("Invalid node #{}",n.id))}
    }
    let mut visiting=BTreeSet::new();let mut done=BTreeMap::new();let mut code=String::new();
    // Validate every authored node, even disconnected ones; deterministic order.
    for &id in nodes.keys(){emit(id,&nodes,subgraphs,function=="frag",&mut visiting,&mut done,&mut code)?;}
    if done.get(&body.output)!=Some(&Ty::Color){return Err("Output must be a Color node".into())}
    Ok(format!("vec4 {function}(vec4 source, vec4 mainColor) {{\n{code}    return clamp(n{}, 0.0, 1.0);\n}}\n",body.output))
}
fn emit(id:u16,nodes:&BTreeMap<u16,&Node>,subs:&BTreeMap<String,usize>,outer:bool,visiting:&mut BTreeSet<u16>,done:&mut BTreeMap<u16,Ty>,code:&mut String)->Result<Ty,String>{
    if let Some(t)=done.get(&id){return Ok(*t)}
    let n=nodes.get(&id).ok_or_else(||format!("Missing input node #{id}"))?;
    if !visiting.insert(id){return Err(format!("Cycle at node #{id}"))}
    let types=n.inputs.iter().map(|i|emit(*i,nodes,subs,outer,visiting,done,code)).collect::<Result<Vec<_>,_>>()?;
    let x=|i:usize|format!("n{}",n.inputs[i]);let c=Ty::Color;let f=Ty::Float;
    let (ty,expr)=match n.kind{
        Kind::Source=>(c,if outer{"vec4(source.rgb, 1.0)".into()}else{"source".into()}),
        Kind::MainColor=>(c,"mainColor".into()),
        Kind::Color=>(c,format!("vec4({}, {}, {}, {})",number(n.color.r as f64/255.),number(n.color.g as f64/255.),number(n.color.b as f64/255.),number(n.color.a as f64/255.))),
        Kind::Float=>(f,number(n.scalar)),
        Kind::Multiply|Kind::Add if types==[c,c]=>(c,format!("{} {} {}",x(0),if n.kind==Kind::Multiply{"*"}else{"+"},x(1))),
        Kind::Mix if types==[c,c,f]=>(c,format!("mix({}, {}, clamp({}, 0.0, 1.0))",x(0),x(1),x(2))),
        Kind::Grayscale if types==[c]=>(c,format!("vec4(vec3(dot({}.rgb, vec3(0.2126, 0.7152, 0.0722))), {}.a)",x(0),x(0))),
        Kind::Opacity if types==[c,f]=>(c,format!("vec4({}.rgb, {}.a * clamp({}, 0.0, 1.0))",x(0),x(0),x(1))),
        Kind::Subgraph if types==[c]=>{let i=subs.get(&n.subgraph).ok_or_else(||format!("Unknown or nested subgraph at #{id}"))?;(c,format!("sg{i}({}, mainColor)",x(0)))},
        _=>return Err(format!("Type mismatch on {} node #{id}",n.kind.label())),
    };
    code.push_str(&format!("    {} n{id} = {expr};\n",ty.glsl()));visiting.remove(&id);done.insert(id,ty);Ok(ty)
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn deterministic_typed_graph_and_subgraph(){
        let mut g=Graph::default();let a=g.compile().unwrap();g.body.nodes.reverse();assert_eq!(g.compile().unwrap(),a);
        g.body.nodes.iter_mut().find(|n|n.id==3).unwrap().inputs[1]=3;assert!(g.compile().unwrap_err().contains("Cycle"));
        g=Graph::default();g.body.nodes[1].kind=Kind::Float;assert!(g.compile().unwrap_err().contains("Type mismatch"));
        g=Graph::default();g.subgraphs.insert("tint".into(),Body::default());let mut n=Node::new(4,Kind::Subgraph);n.inputs[0]=3;n.subgraph="tint".into();g.body.nodes.push(n);g.body.output=4;let s=g.compile().unwrap();assert!(s.contains("vec4 sg0(")&&s.contains("sg0(n3, mainColor)"));
        g.body.nodes.last_mut().unwrap().subgraph="bad;".into();assert!(g.compile().is_err());
    }
}
