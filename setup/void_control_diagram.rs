        let x0=1182.0;let y0=top;
        let small=(BODY_FACE,geo.px(15.0),400);
        let tabfont=(BODY_FACE,geo.px(20.0),400);
        for (i,(id,label)) in [("classic","Classic PC"),("modern","Standard"),("custom","Custom")].iter().enumerate(){
            let x=x0+i as f32*225.0;
            let active=profile.as_str()==*id;
            c.rect(geo.x(x),geo.y(y0),geo.x(x+213.0),geo.y(y0+42.0),if active {PINK}else{WHITE},if active{0.85}else{0.12},true);
            c.text(geo.x(x+10.0),geo.y(y0+21.0),label,tabfont,if active{INK}else{WHITE});
            add_hit(&mut hits,w,h,geo.x(x),geo.y(y0),geo.x(x+213.0),geo.y(y0+42.0),MouseHit::Profile(i));
        }
        for (i,label) in ["On foot","Driving","Aircraft","Puzzles"].iter().enumerate(){
            let x=x0+i as f32*168.0;
            let active=*context==i;
            c.rect(geo.x(x),geo.y(y0+49.0),geo.x(x+160.0),geo.y(y0+84.0),if active{PINK}else{WHITE},if active{0.75}else{0.10},true);
            c.text(geo.x(x+9.0),geo.y(y0+66.0),label,tabfont,if active{INK}else{WHITE});
            add_hit(&mut hits,w,h,geo.x(x),geo.y(y0+49.0),geo.x(x+160.0),geo.y(y0+84.0),MouseHit::Context(i));
        }
        let mut keys:Vec<(String,f32,f32,f32,f32)>=Vec::new();
        let key_rows=[
            "Esc F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12",
            "Grave 1 2 3 4 5 6 7 8 9 0 Minus Equals Backspace",
            "Tab Q W E R T Y U I O P LBracket RBracket Backslash",
            "CapsLock A S D F G H J K L Semicolon Quote Enter",
            "Shift Z X C V B N M Comma Period Slash Shift",
            "Ctrl Win Alt Space Alt Win Ctrl"];
        let ky=y0+275.0;
        for (r,row) in key_rows.iter().enumerate(){
            let mut x=x0+4.0;
            for k in row.split_whitespace(){
                let kw=match k{"Space"=>210.0,"Backspace"|"Enter"|"Shift"=>56.0,"Tab"|"CapsLock"|"Ctrl"|"Backslash"=>43.0,_=>30.0};
                keys.push((k.to_owned(),x,ky+r as f32*30.0,kw-2.0,27.0));x+=kw;
            }
        }
        for (k,x,y) in [("Up",500.0,120.0),("Left",470.0,150.0),("Down",500.0,150.0),("Right",530.0,150.0)]{keys.push((k.into(),x0+x,ky+y,28.0,27.0));}
        c.rect(geo.x(x0+576.0),geo.y(ky+6.0),geo.x(x0+664.0),geo.y(ky+154.0),WHITE,0.16,true);
        for (k,x,y,kw,kh) in [("Mouse1",581.0,11.0,35.0,46.0),("Mouse2",623.0,11.0,35.0,46.0),("Mouse3",615.0,11.0,9.0,24.0),("Mouse4",568.0,62.0,12.0,21.0),("Mouse5",568.0,85.0,12.0,21.0)]{keys.push((k.into(),x0+x,ky+y,kw,kh));}
        let mut named=bindings.clone();
        named.push(("VOID overlay".into(),"F9".into()));named.push(("VOID settings".into(),"F10".into()));
        if *context<3 {
            named.push((["Shoot","Accelerate","Throttle up"][*context].into(),"Mouse1".into()));
            named.push((["Aim","Brake","Throttle down"][*context].into(),"Mouse2".into()));
        }
        let mut calls:Vec<(f32,f32,String)>=Vec::new();
        for (k,x,y,kw,kh) in &keys{
            let labels:Vec<&str>=named.iter().filter(|(_,bind)|bind.split(',').any(|b|b.trim().eq_ignore_ascii_case(k))).map(|(l,_)|l.as_str()).collect();
            let active=!labels.is_empty();
            c.rect(geo.x(*x),geo.y(*y),geo.x(x+kw),geo.y(y+kh),WHITE,if active{0.24}else{0.09},true);
            let key=match k.as_str(){"CapsLock"=>"Caps","Backspace"=>"Back","Mouse1"=>"L","Mouse2"=>"R","Mouse3"=>"","Mouse4"=>"4","Mouse5"=>"5","LBracket"=>"[","RBracket"=>"]","Backslash"=>"\\","Grave"=>"\x60","Minus"=>"-","Equals"=>"=","Semicolon"=>";","Quote"=>"'","Comma"=>",","Period"=>".","Slash"=>"/",other=>other};
            c.text(geo.x(x+3.0),geo.y(y+kh/2.0),key,small,WHITE);
            if active && !calls.iter().any(|(_,_,label)|label==&labels.join(" / ")) {calls.push((x+kw/2.0,y+kh/2.0,labels.join(" / ")));}
        }
        // Place labels in dedicated lanes; use a single accent for all connections.
        calls.sort_by(|a,b|a.0.total_cmp(&b.0));
        let upper:Vec<_>=calls.iter().filter(|(_,y,_)|*y<ky+85.0).collect();
        let lower:Vec<_>=calls.iter().filter(|(_,y,_)|*y>=ky+85.0).collect();
        for (group,above) in [(upper,true),(lower,false)]{
            for (i,(x,y,label)) in group.into_iter().enumerate(){
                let tx=x0+(i%4) as f32*170.0;
                let ty=if above{y0+102.0+(i/4) as f32*23.0}else{ky+205.0+(i/4) as f32*23.0};
                let elbow=if above{ty+10.0}else{ty-10.0};
                c.rect(geo.x(*x),geo.y(y.min(elbow)),geo.x(x+1.0),geo.y(y.max(elbow)),PINK,0.65,true);
                c.rect(geo.x(x.min(tx)),geo.y(elbow),geo.x(x.max(tx)+1.0),geo.y(elbow+1.0),PINK,0.65,true);
                let fitted=c.fitted(label,small,geo.s(165.0));
                c.text(geo.x(tx),geo.y(ty),&fitted,small,WHITE);
            }
        }
        c.text(geo.x(x0),geo.y(ky+367.0),"Numpad and unassigned controls remain editable in the list.",small,DIM);
        c.text(geo.x(x0),geo.y(ky+392.0),"Select a binding and press Enter. Esc cancels; Delete clears.",small,DIM);
