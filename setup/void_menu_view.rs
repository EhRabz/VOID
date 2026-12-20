fn view(s:&State)->View {
    let tabs=tabs(s);let tab=s.menu.look.tab.min(tabs.len()-1);let list=rows(&tabs[tab]);
    let at=s.menu.look.row.get(tab).copied().unwrap_or(0).min(list.len()-1);
    let map=batch_read();let mut lines=Vec::new();let mut picked=0;let mut n=0;let mut pending_any=false;
    for section in &tabs[tab].sections {
        lines.push(Line::Heading(section.title.to_uppercase()));
        for &item in &section.items {
            let Item::Batch(i)=item;if n==at {picked=lines.len();}n+=1;
            let f=&BATCH[i];let raw=batch_value(i,&map);let pending=raw!=batch_running(i);pending_any|=pending;
            let choices=batch_choices(i,&map);let values=choices.iter().map(|v|batch_label(i,v,&map,false)).collect();
            lines.push(Line::Row{label:f.label.to_owned(),description:format!("{} | {}",f.description,if batch_live(i){"Live"}else{"Restart"}),value:batch_label(i,&raw,&map,false),values,control:if f.switch {Control::Switch(raw=="1")}else{Control::Choice},dim:choices.len()==1,pending});
        }
    }
    let Item::Batch(i)=list[at];let f=&BATCH[i];let value=batch_value(i,&map);let choices=batch_choices(i,&map);
    let options=if i>=CONTROL_FIRST {vec![("Rebind".into(),false),("Restore default".into(),false)]}else{choices.iter().map(|v|(batch_label(i,v,&map,true),v==&value)).collect()};
    let mut notes=vec![format!("{}\tCurrent session: {}",if batch_live(i){"LIVE WHEN SUPPORTED"}else{"RESTART REQUIRED"},if i==21 && larp_gpu::dlssfg::running().is_none(){"None active".to_owned()}else{batch_name(i,&batch_running(i))})];
    if i>=CONTROL_FIRST {notes.push("Select or press Enter to bind a key. Release the initiating input, then press a key or Mouse3/4/5. Esc cancels; Delete clears. Reset restores the default. Some controls share keys in different gameplay contexts.".into());}
    if i==6 {notes.push("Sizes use the selected output resolution and 16-pixel alignment.".to_owned());}
    if f.optional {notes.push("Off removes the batch override; runtime default applies.".to_owned());}
    if i==21||i==22 {
        let status=larp_gpu::dlssfg::status();
        if !status.is_empty(){notes.push(status);}
        notes.push("FSR/DittoSR: up to 2x; MVFG: up to 6x; DLSS depends on GPU and unlocker support.".to_owned());
        if larp_gpu::dlssfg::generated_each()==0 {notes.push("No generated frames active right now.".to_owned());}
    }
    if i==20 {notes.push(format!("Unlocker installed: {}. Startup request: {}. Restart to change; actual DLSS FG availability depends on the runtime and GPU.",if std::env::var("VOID_MFG_INSTALLED").as_deref()==Ok("1"){"Yes"}else{"No"},batch_name(i,&batch_running(i))));}
    if i==7 {notes.push("Model hints depend on the installed DLSS model. Preset L remains the baseline.".to_owned());}
    if i==22 && map.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){notes.push("Choose a frame generator first.".to_owned());}else if choices.len()==1 {notes.push("Fixed launch-script value.".to_owned());}
    let diagram=if tab==2 {Some((void_controls::profile().as_str().to_owned(),control_context(),BATCH[CONTROL_FIRST..].iter().filter(|f|control_in_context(f.key,control_context())).map(|f|(f.label.split(" (").next().unwrap_or(f.label).to_owned(),void_controls::format_binding(f.key))).collect()))}else{None};
    View {diagram,chinese:false,title:"VOID  /  SETTINGS".into(),tabs:tabs.iter().map(|t|t.name.to_uppercase()).collect(),tab,lines,picked,
        help_title:f.label.to_owned(),help_text:f.description.to_owned(),options,choosing:s.menu.look.choosing,notes,
        foot_note:s.menu.note.clone().or_else(||Some(if pending_any {"Click controls | Scroll rows | Right-click back | Some changes need restart"} else {"Click controls | Scroll rows | Right-click back"}.to_owned())),pad:s.menu.look.pad,ask_reset:s.menu.look.ask_reset,see:20,text:1.0,
        words:Words{options:"Options".into(),buttons:[("RESET TAB",'Y'),("RESET",'X'),("TAB",'T'),("SELECT",'A'),("BACK",'B')].map(|(w,k)|(w.to_owned(),k)),reset_title:"RESET THIS TAB?".into(),reset_text:if tab==2 {"Reset Custom to Classic PC? This replaces all custom bindings.".into()}else{"Restore the VOID defaults for this tab. Supported upscaling and FG changes apply live; others need restart.".into()},yes:"YES".into(),no:"NO".into()}}
}
