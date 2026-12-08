//! Explicit opt-in collision matrix in Engine bit-index format.
//! Absence of a matrix preserves the external player's existing settings.
use serde_json::{Value,Map};
use super::{PhysicsBackendDescriptor,BOX2D_WEB};

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct CollisionMatrix {
    rows:[Option<u32>;32],
}
impl CollisionMatrix {
    pub fn parse(value:&Value)->Result<Self,String>{
        let object=value.as_object().ok_or("collisionMatrix: expected object keyed by bit index")?;
        if object.is_empty() || object.len()>32 {return Err("collisionMatrix: expected 1..32 explicit rows".into());}
        let mut rows=[None;32];
        for (key,value) in object {
            let index=key.parse::<usize>().ok().filter(|i|*i<32 && i.to_string()==*key)
                .ok_or_else(||format!("collisionMatrix: invalid bit index {key}"))?;
            rows[index]=Some(bits(value).map_err(|e|format!("collisionMatrix[{index}]: {e}"))?);
        }
        for i in 0..32 {
            let Some(mask)=rows[i] else {continue};
            for (j,row) in rows.iter().enumerate() {
                if mask & (1u32<<j)!=0 {
                    let other=row.ok_or_else(||format!("collisionMatrix[{i}]: referenced bit {j} has no explicit row"))?;
                    if other & (1u32<<i)==0 {
                        return Err(format!("collisionMatrix: asymmetric rows {i} and {j}"));
                    }
                }
            }
        }
        Ok(Self{rows})
    }
    /// An explicitly authored row, including a zero mask. Undefined and
    /// out-of-range bit indices have no row; never shift an unchecked index.
    pub fn row_mask(&self, bit: usize) -> Option<u32> {
        self.rows.get(bit).copied().flatten()
    }

    /// Pair state for the authored matrix, not runtime contact evidence.
    /// None means at least one row is undeclared (or index is invalid).
    pub fn allows_pair(&self, a: usize, b: usize) -> Option<bool> {
        let left = self.row_mask(a)?;
        let right = self.row_mask(b)?;
        Some(left & (1u32 << b) != 0 && right & (1u32 << a) != 0)
    }

    /// Explicit authoring template, not an inferred player matrix.
    pub fn default_group_only() -> Self {
        let mut rows = [None; 32];
        rows[0] = Some(1);
        Self { rows }
    }

    /// Persist only declared rows, including explicit zero masks.
    pub fn authored_settings(&self) -> Value {
        Value::Object(self.rows.iter().enumerate().filter_map(|(bit, row)|
            row.map(|mask| (bit.to_string(), Value::from(mask)))).collect())
    }

    pub fn declare_group(&mut self, bit: usize) -> Result<(), String> {
        let row = self.rows.get_mut(bit).ok_or("Invalid collision group bit")?;
        if row.is_none() { *row = Some(0); }
        Ok(())
    }

    /// Removing a category also removes every incoming reference. Keep
    /// at least one explicit row; inheritance is a separate author action.
    pub fn remove_group(&mut self, bit: usize) -> Result<(), String> {
        let row = self.rows.get(bit).ok_or("Invalid collision group bit")?;
        if row.is_none() { return Ok(()); }
        if self.rows.iter().flatten().count() == 1 {
            return Err("Keep at least one explicit group or choose player matrix inheritance".into());
        }
        self.rows[bit] = None;
        for row in self.rows.iter_mut().flatten() { *row &= !(1u32 << bit); }
        Ok(())
    }

    pub fn set_pair(&mut self, a: usize, b: usize, allowed: bool) -> Result<(), String> {
        // Validate both endpoints before mutation (including diagonal pairs).
        let left = self.row_mask(a).ok_or("First collision group is undeclared or invalid")?;
        let right = self.row_mask(b).ok_or("Second collision group is undeclared or invalid")?;
        let set = |mask: u32, bit: usize| if allowed { mask | (1u32 << bit) } else { mask & !(1u32 << bit) };
        self.rows[a] = Some(set(left, b));
        self.rows[b] = Some(set(right, a));
        Ok(())
    }

    /// Full replacement in Engine Settings. Undefined categories have a
    /// zero mask, rather than inheriting unrelated player override settings.
    pub fn engine_settings(&self)->Value{
        Value::Object((0..32).map(|i|(i.to_string(),Value::from(self.rows[i].unwrap_or(0))))
            .collect::<Map<String,Value>>())
    }
    pub fn require_category(&self,category:u32)->Result<(),String>{
        if !category.is_power_of_two(){return Err("_group: expected exactly one collision category bit".into());}
        let i=category.trailing_zeros() as usize;
        if self.rows[i].is_none(){return Err(format!("collisionMatrix[{i}]: missing explicit row for category {category}"));}
        Ok(())
    }
    pub fn validate_collider(&self,collider:&Value,body:Option<&Value>)->Result<(),String>{
        let own=group(collider)?;
        let effective=if own==1 {body.map(group).transpose()?.unwrap_or(own)}else{own};
        self.require_category(effective)
    }
    pub fn validate_body(&self,body:&Value)->Result<(),String>{ self.require_category(group(body)?) }
}

fn bits(value:&Value)->Result<u32,String>{
    value.as_i64().filter(|n|(-2147483648..=4294967295).contains(n))
        .map(|n|n as u32).ok_or_else(||"expected signed or unsigned 32-bit mask".into())
}
fn group(record:&Value)->Result<u32,String>{
    let category=record.get("_group").map(bits).transpose()?.unwrap_or(1);
    if !category.is_power_of_two(){return Err("_group: expected exactly one collision category bit".into());}
    Ok(category)
}

/// Cached authoring configuration, not a claim that the package is installed.
#[derive(Clone,Debug)]
pub struct ConfiguredPhysicsBackend {
    pub descriptor:&'static PhysicsBackendDescriptor,
    pub collision_matrix:Option<CollisionMatrix>,
}
impl ConfiguredPhysicsBackend {
    pub fn box2d_web(collision_matrix:Option<CollisionMatrix>)->Self {
        Self{descriptor:&BOX2D_WEB,collision_matrix}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn canonical_rows_signed_masks_and_symmetry(){
        let m=CollisionMatrix::parse(&json!({"0":-2147483647,"31":1})).unwrap();
        assert_eq!(m.engine_settings()["0"],2147483649u32);
        assert_eq!(m.engine_settings()["31"],1);
        assert_eq!(m.engine_settings()["12"],0);
        assert_eq!(m.engine_settings().as_object().unwrap().len(),32);
        for invalid in [json!({"01":1}),json!({"32":0}),json!({"0":4294967296u64}),
            json!({"0":1.5}),json!({"0":2}),json!({"0":2,"1":0}),json!({}),json!([])]{
            assert!(CollisionMatrix::parse(&invalid).is_err(),"{invalid}");
        }
    }
    #[test]
    fn visual_pair_state_preserves_undefined_zero_and_high_bit() {
        let m = CollisionMatrix::parse(&json!({"0":-2147483647,"1":0,"31":1})).unwrap();
        assert_eq!(m.row_mask(0), Some(2147483649));
        assert_eq!(m.row_mask(1), Some(0));
        assert_eq!(m.row_mask(2), None);
        assert_eq!(m.row_mask(31), Some(1));
        assert_eq!(m.row_mask(32), None);
        assert_eq!(m.allows_pair(0, 0), Some(true));
        assert_eq!(m.allows_pair(0, 31), Some(true));
        assert_eq!(m.allows_pair(31, 0), Some(true));
        assert_eq!(m.allows_pair(1, 31), Some(false));
        assert_eq!(m.allows_pair(31, 31), Some(false));
        assert_eq!(m.allows_pair(0, 2), None);
        assert_eq!(m.allows_pair(2, 0), None);
        assert_eq!(m.allows_pair(usize::MAX, 0), None);
        assert_eq!(m.allows_pair(0, usize::MAX), None);
        assert_eq!(m.engine_settings()["2"], 0);
    }

    #[test]
    fn matrix_authoring_preserves_symmetry_and_explicit_rows() {
        let mut m = CollisionMatrix::default_group_only();
        assert!(m.remove_group(0).is_err());
        let original = m.clone();
        assert!(m.set_pair(0, 31, true).is_err());
        assert!(m.declare_group(32).is_err());
        assert_eq!(m, original);
        m.declare_group(31).unwrap();
        m.set_pair(0, 31, true).unwrap();
        m.set_pair(31, 31, true).unwrap();
        assert_eq!(m.authored_settings(), json!({"0":2147483649u32,"31":2147483649u32}));
        assert_eq!(CollisionMatrix::parse(&m.authored_settings()).unwrap(), m);
        m.set_pair(31, 31, false).unwrap();
        m.set_pair(0, 31, false).unwrap();
        assert_eq!(m.row_mask(31), Some(0));
        m.set_pair(31, 0, true).unwrap();
        m.remove_group(31).unwrap();
        assert_eq!(m, original);
        assert_eq!(m.authored_settings(), json!({"0":1}));
    }

    #[test]
    fn collider_inherits_body_group_only_when_default(){
        let m=CollisionMatrix::parse(&json!({"0":1,"31":0})).unwrap();
        let body=json!({"_group":-2147483648i64});
        assert!(m.validate_body(&body).is_ok());
        assert!(m.validate_collider(&json!({"_group":1}),Some(&body)).is_ok());
        assert!(m.validate_collider(&json!({"_group":4}),Some(&body)).unwrap_err().contains("[2]"));
        assert!(m.validate_collider(&json!({"_group":1}),None).is_ok());
        let missing=CollisionMatrix::parse(&json!({"0":1})).unwrap();
        assert!(missing.validate_collider(&json!({}),Some(&body)).unwrap_err().contains("[31]"));
    }
}
