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
    page.add_init_script("""window.sent=[];window.ipc={postMessage:s=>{
      const cmd=JSON.parse(s); if(cmd.cmd==='scope'){
        window.lastSpectrum = cmd.spectrum;
        const samples = cmd.spectrum
          ? [0,5000,10000,30000,9000,7000,18000,12000,13000,4000,7500,15000,7000,6000,0]
          : [0,-12000,5000,-15000,0];
        setTimeout(()=>window.__yamEvent({type:'scope',spectrum:cmd.spectrum,samples}),1);
      }else sent.push(cmd);
    }}""")
    page.goto((root/"ui"/"index.html").as_uri())
    def emit(kind, **kwargs):
        page.evaluate("ev=>window.__yamEvent(ev)",dict(type=kind,**kwargs))
    def last():
        return page.evaluate("sent.at(-1)")
    def click(selector):
        page.locator(selector).first.click()
    def play(source):
        emit("queue_updated", tracks=tracks, index=2, source=source)
        emit("now_playing", track=tracks[2], index=2, loading=False)
        emit("playback_tick", position_secs=3, is_loaded=True, is_paused=False)
    emit("ready",version="0.5.0",volume=.8)
    click("#btn-oauth")
    assert last()["cmd"]=="open_oauth"
    click("#btn-oauth")
    assert last()["cmd"]=="cancel_oauth"
    emit("logged_in",account={"display_name":"Tester","uid":5})
    emit("wave_tracks",tracks=tracks[:5],append=False)
    click("#btn-wave-queue")
    assert not page.get_by_text("Далее в потоке").count()
    click('[data-wave-val="sad"]')
    assert last()["cmd"]=="set_wave_settings" and last()["mood_energy"]=="sad"
    play("wave")
    click("#btn-close-queue")
    page.wait_for_function("window.lastSpectrum === true")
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
    page.wait_for_function("window.lastSpectrum === false")
    assert page.evaluate("localStorage.getItem('yamrust.scopeMode')")=="waveform"
    click("#btn-wave-expand")
    assert page.is_visible("#focus-scope")
    assert page.locator("#focus-scope").get_attribute("aria-label").startswith("Осциллограмма")
    click("#focus-scope")
    page.wait_for_function("window.lastSpectrum === true")
    assert page.evaluate("localStorage.getItem('yamrust.scopeMode')")=="spectrum"
    assert page.locator("#wave-scope").get_attribute("aria-label").startswith("Спектр")
    click("#btn-focus-tab-lyrics")
    assert not page.is_visible("#focus-scope") and page.is_visible("#focus-lyrics-pane")
    click("#btn-focus-close")
    assert page.is_visible("#tab-wave")
    emit("liked_tracks",tracks=tracks,liked_ids=["0","1"])
    click('[data-tab="collection"]')
    click("#col-likes-preview .track-row:first-child .credit:nth-of-type(2)")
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
        click('[data-tab="collection"]')
        click("#col-likes-preview .track-row:first-child .credit:nth-of-type(2)")
        print("PASS",w,h)
    assert not errors,errors
    browser.close()
