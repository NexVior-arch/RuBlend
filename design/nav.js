/* Navigasi antar layar. Tidak mengubah tampilan. */
(function(){
  var rules=[
    [/new project|continue editing|empty scene|default cube|back to viewport|open in viewport|\bviewport\b|\bdone\b/i,'landscape_3d_editor.html'],
    [/import/i,'import_asset_project.html'],
    [/mcp/i,'mcp_server_settings.html'],
    [/\bhome\b/i,'home_dashboard.html'],
    [/edit mode|edit mesh/i,'edit_mode.html'],
    [/sculpt/i,'sculpt_mode.html'],
    [/uv editor|uv unwrap/i,'split_screen_uv_editor.html'],
    [/texture editor|texture paint/i,'texture_paint_editor.html'],
    [/weight paint|rigging|armature/i,'rigging_weight_paint.html'],
    [/properties/i,'properties_panel.html'],
    [/sorting|menus/i,'all_dropdown_menus.html'],
    [/add object|help/i,'dialogs_toasts.html'],
    [/character|sword|\.m3d/i,'object_asset_detail.html']
  ];
  document.addEventListener('click',function(e){
    var el=e.target.closest('button,a,[role=button],.cursor-pointer');
    if(!el||el.closest('.ui-dialog'))return;
    var t=(el.textContent+' '+(el.title||'')+' '+(el.getAttribute('aria-label')||'')).replace(/\s+/g,' ').trim();
    if(t.length>120)return;
    for(var i=0;i<rules.length;i++){
      if(rules[i][0].test(t)){e.preventDefault();if(!location.pathname.endsWith(rules[i][1]))location.href=rules[i][1];return;}
    }
  });
  /* Tekan lama logo: menu untuk editor lama atau ganti mode layar. */
  var timer;
  document.addEventListener('touchstart',function(e){
    var img=e.target.closest('img[src="logo.png"]');
    if(img&&window.App)timer=setTimeout(function(){
      UI.pilih('Menu tersembunyi',[['Editor lama',function(){App.openEditor();}],['Ganti mode layar',function(){App.toggleFit();}]]);
    },700);
  },{passive:true});
  ['touchend','touchmove','touchcancel'].forEach(function(n){document.addEventListener(n,function(){clearTimeout(timer);},{passive:true});});
})();
