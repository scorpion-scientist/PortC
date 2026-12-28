//! Construct matching inputs and compare every slot, including all edges.
use super::synthesis::element;
use super::*;
use crate::lower::local;
pub fn boundary(r: &Region, name: &str, tag: &str) -> (String, String, usize) {
    let n = if r.linked() { 3 } else { 6 };
    let links = r
        .shape
        .fields
        .iter()
        .filter(|(_, t)| *t == Sort::Identity)
        .count();
    let roots = r
        .arguments
        .iter()
        .filter(|(_, t)| *t == Sort::Identity)
        .count();
    let rounds = 3usize.pow((links * 3 + roots).min(8) as u32).max(243);
    let mut c = format!("{{for(unsigned pc_i=0;pc_i<{rounds};++pc_i){{unsigned pc_k=pc_i;");
    let mut rs = format!("{{for pc_i in 0..{rounds}usize{{let mut pc_k=pc_i;");
    let mut ca = vec![];
    let mut ra = vec![];
    for (i, (_, t)) in r.arguments.iter().enumerate() {
        if *t == Sort::Identity {
            c += &format!("unsigned pc_a{i}=pc_k%3;pc_k/=3;");
            rs += &format!("let pc_a{i}=pc_k%3;pc_k/=3;");
            ca.push(format!("&slots[pc_a{i}]"));
        } else {
            c += &format!("unsigned pc_a{i}=pc_i*2654435761u+{i}u;");
            rs += &format!("let pc_a{i}=(pc_i as u32).wrapping_mul(2654435761).wrapping_add({i});");
            ca.push(format!("pc_a{i}"));
        }
        ra.push(format!("pc_a{i}"));
    }
    let init = if r.linked() {
        format!("struct {}", r.shape.label)
    } else {
        "unsigned".into()
    };
    c += &format!("{init} slots[{n}];");
    rs += &format!("let mut slots=[{}::default();{n}];", element(r));
    let mut co = String::new();
    let mut ro = String::new();
    let scalar = vec![(String::new(), Sort::Word32)];
    for j in 0..n {
        for (idx, (k, t)) in (if r.linked() { &r.shape.fields } else { &scalar })
            .iter()
            .enumerate()
        {
            let mut a = format!("slots[{j}]");
            let mut b = a.clone();
            if r.linked() {
                a += &format!(".{k}");
                b += &format!(".{}", local(k))
            }
            let mut observed = a.clone();
            if *t == Sort::Identity {
                c += &format!("{a}=&slots[pc_k%3];pc_k/=3;");
                rs += &format!("{b}=pc_k%3;pc_k/=3;");
                observed = format!("{a}-slots")
            } else {
                let bias = 17 + idx + 9 * j;
                c += &format!("{a}=pc_i+{bias};");
                rs += &format!("{b}=pc_i as u32+{bias};");
            }
            co += &format!("printf(\" %u\",(unsigned)({observed}));");
            ro += &format!("print!(\" {{}}\",{b});");
        }
    }
    c += &format!("printf(\"{tag} %u\",pc_i);");
    rs += &format!("print!(\"{tag} {{}}\",pc_i);");
    let cc = format!("{name}({})", ca.join(","));
    let rr = format!("{tag}(&mut slots,{})", ra.join(","));
    if r.returns_word {
        c += &format!("printf(\" %u\",{cc});");
        rs += &format!("print!(\" {{}}\",{rr});");
    } else {
        c += &format!("{cc};");
        rs += &format!("{rr};")
    }
    (
        c + &co + "puts(\"\");}}\n",
        rs + &ro + "println!();}}\n",
        rounds,
    )
}
