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
        let offset=if *context==1 {
            let wanted=void_controls::keyboard_driving_wanted();
            let running=crate::vehicle::keyboard_driving();
            let y=y0+91.0;
            c.rect(geo.x(x0),geo.y(y),geo.x(x0+664.0),geo.y(y+34.0),WHITE,0.09,true);
            let status=if wanted==running{if wanted{"On"}else{"Off"}}else if wanted{"On (restart required)"}else{"Off (restart required)"};
            c.text(geo.x(x0+9.0),geo.y(y+17.0),"Keyboard Driving",tabfont,WHITE);
            c.text_right(geo.x(x0+654.0),geo.y(y+17.0),status,small,if wanted{PINK}else{DIM});
            add_hit(&mut hits,w,h,geo.x(x0),geo.y(y),geo.x(x0+664.0),geo.y(y+34.0),MouseHit::KeyboardDriving);
            let y=y+39.0;
            let enabled=void_controls::vehicle_auto_center();
            c.rect(geo.x(x0),geo.y(y),geo.x(x0+664.0),geo.y(y+34.0),WHITE,0.09,true);
            c.text(geo.x(x0+9.0),geo.y(y+17.0),"Camera Auto-Recenter",tabfont,WHITE);
            c.text_right(geo.x(x0+654.0),geo.y(y+17.0),if enabled{"On"}else{"Off"},small,if enabled{PINK}else{DIM});
            add_hit(&mut hits,w,h,geo.x(x0),geo.y(y),geo.x(x0+664.0),geo.y(y+34.0),MouseHit::CameraRecenter);
            let y=y+38.0;
            let delay=void_controls::void_camera_delay();
            c.text(geo.x(x0+9.0),geo.y(y+15.0),"Recenter Delay",tabfont,if enabled{WHITE}else{DIM});
            c.text_right(geo.x(x0+654.0),geo.y(y+15.0),&format!("{delay:.1} s"),small,if enabled{WHITE}else{DIM});
            let left=x0+250.0;let width=320.0;let cy=y+16.0;
            c.rect(geo.x(left),geo.y(cy-2.0),geo.x(left+width),geo.y(cy+2.0),WHITE,0.20,true);
            let thumb=left+width*delay/10.0;
            c.rect(geo.x(left),geo.y(cy-2.0),geo.x(thumb),geo.y(cy+2.0),if enabled{PINK}else{DIM},0.85,true);
            c.rect(geo.x(thumb-4.0),geo.y(cy-9.0),geo.x(thumb+4.0),geo.y(cy+9.0),if enabled{PINK}else{DIM},1.0,true);
            if enabled {
                for i in 0..=20u8 {
                    let x=left+width*f32::from(i)/20.0;
                    add_hit(&mut hits,w,h,geo.x(x-width/40.0),geo.y(cy-13.0),geo.x(x+width/40.0),geo.y(cy+13.0),MouseHit::CameraDelay(i));
                }
            }
            116.0
        }else{0.0};
        let mut named=bindings.clone();
        named.push(("VOID overlay".into(),"F9".into()));named.push(("VOID settings".into(),"F10".into()));
        if *context==1 && void_controls::keyboard_driving_wanted() {
            named.push(("Vehicle fire".into(),"Mouse1".into()));
        }else if *context<3 {
            named.push((["Shoot","Accelerate","Throttle up"][*context].into(),"Mouse1".into()));
            named.push((["Aim","Brake","Throttle down"][*context].into(),"Mouse2".into()));
        }
        // Two columns fit the F10 sidebar. Balance rows above and below the
        // keyboard; include every action, including unbound and numpad keys.
        let split=((named.len()+3)/4*2).min(named.len());
        let top_rows=(split+1)/2;
        let bottom_rows=(named.len()-split+1)/2;
        let row_h=if *context==1{23.0}else{28.0};
        let label_font=(BODY_FACE,geo.px(17.0),400);
        let badge_font=(BODY_FACE,geo.px(15.0),400);
        let ky=y0+99.0+offset+top_rows as f32*row_h+14.0;
        let bottom_y=ky+193.0;
        for (group,start_y) in [(&named[..split],y0+99.0+offset),(&named[split..],bottom_y)] {
            for (i,(label,binding)) in group.iter().enumerate() {
                let x=x0+(i%2) as f32*340.0;
                let y=start_y+(i/2) as f32*row_h;
                let unbound=binding.eq_ignore_ascii_case("(unbound)") || binding.eq_ignore_ascii_case("unbound") || binding.eq_ignore_ascii_case("none");
                let shown=if unbound {"Unbound".to_owned()}else{binding.replace("Mouse1","LMB").replace("Mouse2","RMB")};
                let badge_w=(c.width(&shown,badge_font)/geo.s(1.0)+18.0).clamp(34.0,145.0);
                let label_w=326.0-badge_w-8.0;
                let label=c.fitted(label,label_font,geo.s(label_w));
                let bx=x+326.0-badge_w;
                c.text(geo.x(x+2.0),geo.y(y+12.0),&label,label_font,WHITE);
                c.rect(geo.x(bx),geo.y(y+1.0),geo.x(bx+badge_w),geo.y(y+23.0),WHITE,0.07,true);
                c.outline(geo.x(bx),geo.y(y+1.0),geo.x(bx+badge_w),geo.y(y+23.0),geo.s(1.0),if unbound{DIM}else{PINK},0.85);
                let fitted=c.fitted(&shown,badge_font,geo.s(badge_w-10.0));
                let tw=c.width(&fitted,badge_font);
                c.text(geo.x(bx+badge_w/2.0)-tw/2.0,geo.y(y+12.0),&fitted,badge_font,if unbound{DIM}else{WHITE});
            }
        }
        let mut keys:Vec<(String,f32,f32,f32,f32)>=Vec::new();
        let key_rows=[
            "Esc F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12",
            "Grave 1 2 3 4 5 6 7 8 9 0 Minus Equals Backspace",
            "Tab Q W E R T Y U I O P LBracket RBracket Backslash",
            "CapsLock A S D F G H J K L Semicolon Quote Enter",
            "Shift Z X C V B N M Comma Period Slash Shift",
            "Ctrl Win Alt Space Alt Win Ctrl"];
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
        for (k,x,y,kw,kh) in &keys{
            let labels:Vec<&str>=named.iter().filter(|(_,bind)|bind.split(',').any(|b|b.trim().eq_ignore_ascii_case(k))).map(|(l,_)|l.as_str()).collect();
            let active=!labels.is_empty();
            c.rect(geo.x(*x),geo.y(*y),geo.x(x+kw),geo.y(y+kh),WHITE,if active{0.24}else{0.09},true);
            let key=match k.as_str(){"CapsLock"=>"Caps","Backspace"=>"Back","Mouse1"=>"L","Mouse2"=>"R","Mouse3"=>"","Mouse4"=>"4","Mouse5"=>"5","LBracket"=>"[","RBracket"=>"]","Backslash"=>"\\","Grave"=>"\x60","Minus"=>"-","Equals"=>"=","Semicolon"=>";","Quote"=>"'","Comma"=>",","Period"=>".","Slash"=>"/",other=>other};
            c.text(geo.x(x+3.0),geo.y(y+kh/2.0),key,small,WHITE);
        }
        let footer=bottom_y+bottom_rows as f32*row_h+15.0;
        c.text(geo.x(x0),geo.y(footer),"Numpad and unassigned controls remain editable in the list.",small,DIM);
        c.text(geo.x(x0),geo.y(footer+23.0),"Select a binding and press Enter. Esc cancels; Delete clears.",small,DIM);
