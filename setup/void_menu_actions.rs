pub(super) fn act_on(s:&mut State,act:u32) {
    let tabs=tabs(s);let n=tabs.len();s.menu.look.row.resize(n,0);s.menu.look.tab=s.menu.look.tab.min(n-1);
    let tab=s.menu.look.tab;let list=rows(&tabs[tab]);let at=s.menu.look.row[tab].min(list.len()-1);
    let Item::Batch(i)=list[at];
    let map=batch_read();let choices=batch_choices(i,&map);let count=choices.len();let value=batch_value(i,&map);let now=choices.iter().position(|v|v==&value).unwrap_or(0);
    s.menu.note=None;
    if s.menu.look.ask_reset {
        if act&CONFIRM!=0 {s.menu.look.ask_reset=false;batch_reset(s,&list);} else if act&BACK!=0 {s.menu.look.ask_reset=false;}return;
    }
    if let Some(k)=s.menu.look.choosing {
        if act&UP!=0{s.menu.look.choosing=Some((k+count-1)%count)}else if act&DOWN!=0{s.menu.look.choosing=Some((k+1)%count)}else if act&CONFIRM!=0{s.menu.look.choosing=None;batch_set(s,i,k)}else if act&BACK!=0{s.menu.look.choosing=None}return;
    }
    if act&UP!=0{s.menu.look.row[tab]=(at+list.len()-1)%list.len()}
    else if act&DOWN!=0{s.menu.look.row[tab]=(at+1)%list.len()}
    else if act&PREV_PAGE!=0{s.menu.look.tab=(tab+n-1)%n}
    else if act&NEXT_PAGE!=0{s.menu.look.tab=(tab+1)%n}
    else if act&RESET_ALL!=0{s.menu.look.ask_reset=true}
    else if act&RESET!=0{batch_reset(s,&[list[at]])}
    else if i>=CONTROL_FIRST && act&CONFIRM!=0{batch_set(s,i,0)}
    else if i>=CONTROL_FIRST && act&(LEFT|RIGHT)!=0{batch_set(s,i,0)}
    else if act&CONFIRM!=0 && count>2{s.menu.look.choosing=Some(now)}
    else if act&(LEFT|RIGHT|CONFIRM)!=0 && count>1{let to=if act&LEFT!=0{(now+count-1)%count}else{(now+1)%count};batch_set(s,i,to)}
    else if act&BACK!=0{menu::close(s)}
}
