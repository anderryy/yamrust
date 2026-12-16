"""Run with Playwright and local Chrome. All events are fixtures, no account is used."""
from pathlib import Path
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
out = root / "target" / "ui-checks"
out.mkdir(parents=True, exist_ok=True)
credits = [{"id":"11","name":"First, Artist"},{"id":"22","name":"Second"}]
tracks = [dict(id=str(n), title=f"Test track {n}", artists="First, Artist, Second",
               credits=credits, artist_id="11", album="EP", album_id="31", duration_secs=200)
          for n in range(90)]
album = dict(id="31", title="EP", credits=credits, artists=tracks[0]["artists"], artist_id="11",
             labels=["Studio", "Label"], tracks=tracks[:5], year=2026)
artist = dict(id="22", name="Second", monthly_listeners=41234, likes_count=400, albums=[album],
              popular_tracks=tracks[:4])
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="chrome", headless=True)
    page = browser.new_page(reduced_motion="reduce")
    page.set_default_timeout(3000)
    errors = []
    page.on("pageerror", lambda e: (errors.append(str(e)),print(e)))
    # Exercise both clipboard paths without changing the user's clipboard.
    page.add_init_script("""window.copied=[];window.copyMode='normal';
    Object.defineProperty(navigator,'clipboard',{value:{writeText: async value=>{
      if(copyMode!=='normal')throw Error('denied');
      copied.push(value);
    }}});
    document.execCommand=cmd=>{
      if(cmd!=='copy'||copyMode!=='fallback')return false;
      const field=document.activeElement;
      copied.push(field.value.substring(field.selectionStart,field.selectionEnd));
      return true;
    };
    window.sent=[];window.ipc={postMessage:s=>{
      const cmd=JSON.parse(s); if(cmd.cmd==='scope'){
        window.lastScopeMode = cmd.mode;
        const samples = cmd.mode !== 'waveform'
          ? [0,5000,10000,30000,9000,7000,18000,12000,13000,4000,7500,15000,7000,6000,0]
          : [0,-12000,5000,-15000,0];
        setTimeout(()=>window.__yamEvent({type:'scope',mode:cmd.mode,samples}),1);
      }else sent.push(cmd);
    }}""")
    page.goto((root/"ui"/"index.html").as_uri())
    def emit(kind, **kwargs):
        page.evaluate("ev=>window.__yamEvent(ev)",dict(type=kind,**kwargs))
    def last():
        return page.evaluate("sent.at(-1)")
    def click(selector):
        page.locator(selector).first.click()
    def share(expected):
        page.evaluate("window.copied.length=0")
        click("#ctx-share")
        page.wait_for_selector("#share-status")
        assert page.evaluate("window.copied")==[expected]
        assert not page.is_visible("#track-ctx-menu")
    def play(source):
        emit("queue_updated", tracks=tracks, index=2, source=source)
        emit("now_playing", track=tracks[2], index=2, loading=False)
        emit("playback_tick", position_secs=3, is_loaded=True, is_paused=False)
    emit("ready",version="0.5.1",volume=.8,has_token=True)
    assert not page.is_visible("#btn-oauth")
    emit("login_error",message="test")
    assert page.is_visible("#btn-oauth")
    click("#btn-oauth")
    assert last()["cmd"]=="open_oauth"
    click("#btn-oauth")
    assert last()["cmd"]=="cancel_oauth"
    emit("logged_in",account={"display_name":"Tester","uid":5})
    emit("wave_tracks",tracks=tracks[:5],append=False)
    assert page.locator(".nav-tab").all_text_contents()==["Моя волна","Тренды","Поиск","Коллекция"]
    assert page.locator(".top-right-islands.glass-pill .win-controls").count()==1
    click("#btn-brand-home")
    assert page.locator(".brand-popover__row").count()==1
    assert page.inner_text("#app-version-label")=="v0.5.1"
    click("#btn-brand-home")
    click("#btn-wave-queue")
    assert page.is_visible("#wave-queue-drawer [data-wave-axis=language]")
    assert page.is_visible("#wave-queue-drawer [data-wave-axis=diversity]")
    assert not page.get_by_text("Далее в потоке").count()
    click('[data-wave-val="sad"]')
    assert last()["cmd"]=="set_wave_settings" and last()["mood_energy"]=="sad"
    play("wave")
    click('[data-wave-val="favorite"]')
    assert last()["mood_energy"]=="sad" and last()["diversity"]=="favorite"
    play("wave")
    click('[data-wave-val="russian"]')
    assert last()["language"]=="russian" and last()["diversity"]=="favorite"
    play("wave")
    page.screenshot(path=out/"mood.png")
    click("#btn-reset-wave-tune")
    assert last()==dict(cmd="set_wave_settings",mood_energy="all",language="any",diversity="default")
    play("wave")
    click("#btn-close-queue")
    def settings():
        click("#btn-user-menu")
        click("#btn-open-settings")
    page.wait_for_function("window.lastScopeMode === 'fl'")
    settings()
    assert page.locator('[data-scope="fl"]').get_attribute("aria-pressed")=="true"
    click('[data-crossfade="1"]')
    assert last()==dict(cmd="update_settings",crossfade_secs=1)
    emit("settings_updated",crossfade_secs=1)
    assert page.locator('[data-crossfade="1"]').get_attribute("aria-pressed")=="true"
    page.wait_for_timeout(200)
    page.screenshot(path=out/"settings.png")
    assert page.locator("[data-scope]").all_text_contents() == [
        "Подробный спектр", "Классический спектр", "Осциллограмма", "Выкл"
    ]
    viewport = page.viewport_size
    page.set_viewport_size(dict(width=820, height=560))
    assert page.locator("[data-scope]").evaluate_all("""buttons => buttons.every(b =>
        b.scrollWidth <= b.clientWidth && b.scrollHeight <= b.clientHeight &&
        b.getBoundingClientRect().right <= innerWidth)""")
    page.screenshot(path=out/"settings-820.png")
    page.set_viewport_size(viewport)
    click('[data-scope="spectrum"]')
    click("#btn-close-settings")
    page.wait_for_function("window.lastScopeMode === 'spectrum'")
    settings()
    click('[data-scope="fl"]')
    click("#btn-close-settings")
    page.wait_for_function("window.lastScopeMode === 'fl'")
    settings()
    click('[data-scope="waveform"]')
    assert page.evaluate("localStorage.getItem('yamrust.scopeMode')")=="waveform"
    click('[data-scope="off"]')
    click("#btn-close-settings")
    assert not page.is_visible("#wave-scope")
    page.evaluate("window.lastScopeMode=null")
    page.wait_for_timeout(80)
    assert page.evaluate("window.lastScopeMode===null")
    click("#btn-wave-expand")
    assert not page.is_visible("#focus-scope") and not page.is_visible(".focus-side")
    click("#btn-focus-tab-lyrics")
    assert page.is_visible("#focus-lyrics-pane")
    click("#btn-focus-close")
    settings()
    click('[data-scope="spectrum"]')
    click("#btn-close-settings")
    click("#btn-wave-more")
    share("https://music.yandex.ru/album/31/track/2")
    click("#btn-wave-more")
    assert page.is_visible("#track-ctx-menu")
    click("#btn-wave-more")
    assert not page.is_visible("#track-ctx-menu")
    click("#btn-wave-more")
    click("#btn-wave-queue")
    assert not page.is_visible("#track-ctx-menu") and page.is_visible("#wave-queue-drawer")
    click("#btn-close-queue")
    click("#btn-wave-more")
    click("#btn-user-menu")
    assert not page.is_visible("#track-ctx-menu")
    click("#btn-user-menu")
    page.wait_for_function("window.lastScopeMode === 'spectrum'")
    # Check actual pixels above half height, then verify an immediate flat line on pause.
    high_peak = """() => {
        const c = document.querySelector('#wave-scope');
        return c.getContext('2d').getImageData(0,0,c.width,c.height/2).data.some(x=>x);
    }"""
    page.wait_for_function(high_peak)
    assert page.locator("#wave-scope").evaluate("c=>c.width===c.clientWidth")
    emit("playback_tick", position_secs=3, is_loaded=True, is_paused=True)
    assert not page.evaluate(high_peak)
    emit("playback_tick", position_secs=3, is_loaded=True, is_paused=False)
    click("#wave-scope")
    page.wait_for_function("window.lastScopeMode === 'waveform'")
    assert page.evaluate("localStorage.getItem('yamrust.scopeMode')")=="waveform"
    click("#btn-wave-expand")
    assert page.is_visible("#focus-scope")
    assert page.locator("#focus-scope").get_attribute("aria-label").startswith("Осциллограмма")
    click("#focus-scope")
    page.wait_for_function("window.lastScopeMode === 'fl'")
    assert page.evaluate("localStorage.getItem('yamrust.scopeMode')")=="fl"
    assert page.locator("#wave-scope").get_attribute("aria-label").startswith("Подробный спектр")
    click("#focus-scope")
    page.wait_for_function("window.lastScopeMode === 'spectrum'")
    assert page.locator("#focus-scope").get_attribute("data-mode")=="spectrum"
    assert page.locator("#focus-scope").get_attribute("title").startswith("Классический спектр")
    assert page.evaluate("localStorage.getItem('yamrust.scopeMode')")=="spectrum"
    click("#focus-scope")
    click("#focus-scope")
    page.wait_for_function("window.lastScopeMode === 'fl'")
    click("#btn-focus-tab-lyrics")
    assert not page.is_visible("#focus-scope") and page.is_visible("#focus-lyrics-pane")
    click("#btn-focus-close")
    assert page.is_visible("#tab-wave")
    emit("liked_tracks",tracks=tracks,liked_ids=["0","1"])
    click('[data-tab="collection"]')
    click("#btn-dock-more")
    share("https://music.yandex.ru/album/31/track/2")
    row="#col-likes-preview .track-row:nth-child(2)"
    click(row+" .track-more-btn")
    share("https://music.yandex.ru/album/31/track/1")
    page.evaluate("window.copyMode='fallback'")
    for raw_id,path in [("123:45","album/45/track/123"),("678","track/678")]:
        emit("liked_tracks",tracks=[dict(tracks[1],id=raw_id,album_id=None)],liked_ids=[raw_id])
        page.locator("#col-likes-preview .track-row").first.click(button="right")
        share("https://music.yandex.ru/"+path)
    page.evaluate("window.copyMode='denied'")
    click("#col-likes-preview .track-more-btn")
    click("#ctx-share")
    assert page.is_visible("#error-banner") and not page.is_visible("#share-status")
    click("#btn-dismiss-error")
    page.evaluate("window.copyMode='normal'")
    emit("liked_tracks",tracks=tracks,liked_ids=["0","1"])
    second=page.locator("#col-likes-preview .track-row:first-child .credit:nth-of-type(2)")
    second.hover()
    page.wait_for_timeout(200)
    assert second.evaluate("e=>getComputedStyle(e).textDecorationLine==='none' && getComputedStyle(e).textShadow!=='none'")
    second.click()
    assert last()=={"cmd":"load_artist","artist_id":"22"},last()
    emit("artist_page",artist=artist)
    assert "234" in page.inner_text("#artist-listeners")
    click("#artist-releases")
    assert last()["cmd"]=="load_releases"
    emit("releases",artist_id="22",albums=[dict(album,id=str(31+n)) for n in range(17)])
    assert page.locator("#releases-grid .pl-card").count()==17
    click("#releases-grid .pl-card__title")
    emit("album_page",album=album)
    assert "Studio, Label" in page.inner_text("#release-label")
    click("#btn-entity-back")
    assert page.is_visible("#releases-view")
    click("#btn-entity-back")
    assert page.is_visible("#artist-page-view")
    emit("playlists",playlists=[dict(kind=i+1,title=f"Playlist {i+1}",owner_uid=5) for i in range(8)])
    for w,h in [(820,560),(1178,794),(1919,1032)]:
        page.set_viewport_size(dict(width=w,height=h))
        page.wait_for_timeout(80)
        for selector in ("#btn-play","#seek-range"):
            r=page.locator(selector).bounding_box()
            assert abs(r["x"]+r["width"]/2-w/2)<1,(w,selector,r)
        assert page.is_visible("#btn-focus-dock")
        click("#btn-focus-dock")
        page.wait_for_timeout(80)
        assert page.inner_text("#btn-focus-tab-queue")=="Моя волна"
        assert not page.is_visible("#focus-track-list") and page.is_visible("#focus-scope")
        assert page.locator("#focus-scope").evaluate("c=>c.width===c.clientWidth")
        assert page.locator("#focus-overlay").evaluate("c=>c.offsetHeight===innerHeight")
        page.screenshot(path=out/f"wave-{w}.png")
        for source in ["likes","artist","album"]:
            play(source)
            assert page.inner_text("#btn-focus-tab-queue")=="Очередь"
            assert not page.is_visible("#focus-scope") and page.is_visible("#focus-track-list")
            assert page.locator("#focus-queue-next .track-row").count()>40
        page.screenshot(path=out/f"queue-{w}.png")
        bar=page.locator("#focus-seek-range").bounding_box()
        x,y=bar["x"]+bar["width"]/2,bar["y"]+bar["height"]/2
        page.mouse.move(x,y)
        assert page.locator(".seek-tip:visible").inner_text() in ("1:39","1:40")
        page.mouse.down()
        assert last()["cmd"]=="seek" and abs(last()["secs"]-100)<1
        page.mouse.move(x+55,y,steps=6)
        page.mouse.up()
        assert last()["cmd"]=="seek" and last()["secs"]>120
        page.keyboard.press("Escape")
        assert page.is_visible("#artist-page-view")
        page.screenshot(path=out/f"dock-{w}.png")
        click('[data-tab="wave"]')
        assert page.is_visible("#start-my-wave")
        play("wave")
        assert not page.is_visible("#start-my-wave")
        page.screenshot(path=out/f"stage-{w}.png")
        click("#btn-wave-more")
        menu=page.locator("#track-ctx-menu")
        page.wait_for_timeout(180)
        r=menu.bounding_box()
        assert 0<r["x"] and r["x"]+r["width"]<=w and 0<r["y"] and r["y"]+r["height"]<=h
        assert page.locator("#btn-wave-more").evaluate("b=>{const r=b.getBoundingClientRect();return b.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))}")
        page.screenshot(path=out/f"menu-{w}.png")
        page.mouse.click(14,150)
        assert not menu.is_visible()
        click("#btn-wave-queue")
        assert page.is_visible("#wave-queue-drawer")
        page.wait_for_timeout(300)
        assert page.locator("#btn-wave-queue").evaluate("b=>{const r=b.getBoundingClientRect();return b.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))}")
        page.screenshot(path=out/f"mood-{w}.png")
        click("#btn-close-queue")
        click('[data-tab="collection"]')
        click("#col-likes-preview .track-row:first-child .credit:nth-of-type(2)")
        print("PASS",w,h)
    settings()
    click('[data-scope="off"]')
    page.reload()
    emit("ready",version="0.5.1",volume=0.8)
    emit("logged_in",account={"display_name":"Tester","uid":5})
    play("wave")
    assert not page.is_visible("#wave-scope")
    settings()
    assert page.locator('[data-scope="off"]').get_attribute("aria-pressed")=="true"
    assert not errors,errors
    browser.close()
