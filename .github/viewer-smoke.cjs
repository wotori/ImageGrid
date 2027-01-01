// Exercise a stock Viewer binary with a disposable profile. Electron passes
// inspector flags to the application, which selects CLI mode for any argument.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const {spawn} = require('node:child_process')
const {setTimeout: delay} = require('node:timers/promises')

const binary = path.resolve(process.argv[2])
const source = process.argv[3] && path.resolve(process.argv[3])
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'viewer-check-'))
const profile = path.join(home, 'profile')
fs.mkdirSync(profile)
const env = {...process.env}
if(process.platform !== 'win32'){
    Object.assign(env, {HOME: home, CFFIXED_USER_HOME: home,
        XDG_CONFIG_HOME: home, XDG_CACHE_HOME: home, XDG_DATA_HOME: home})
}
delete env.NODE_PATH
delete env.NODE_OPTIONS
const child = spawn(binary, [
    '--inspect-brk=0', '--user-data-dir='+profile, ...source ? [source] : []],
    {cwd:source ? path.dirname(source) : path.dirname(binary), env})
child.stdout.pipe(process.stdout)
const timer = setTimeout(()=>{console.error('Viewer test timed out'); child.kill('SIGKILL');process.exit(1)},60000)
async function run(){
    const socket = await new Promise((ok,fail)=>{
        child.on('error',fail)
        child.on('exit',code=>fail(Error('Exited early '+code)))
        child.stderr.on('data',data=>{
            const url = String(data).match(/Debugger listening on (ws:\/\/127\.0\.0\.1:\d+\/[-\w]+)/)
            if(url) ok(new WebSocket(url[1]))
            else if(/error|failed/i.test(data)) console.error(String(data).slice(0,480)) })
    })
    await new Promise(ok=>socket.onopen=ok)
    let id=0, paused
    const pending = new Map()
    const firstLine = new Promise(ok=>paused=ok)
    socket.onmessage=({data})=>{
        const msg=JSON.parse(data)
        if(msg.method==='Debugger.paused') paused(msg.params.callFrames[0].callFrameId)
        const cb=pending.get(msg.id)
        if(cb){pending.delete(msg.id); cb(msg)}
    }
    function send(method,params={}){
        return new Promise((ok,fail)=>{
            pending.set(++id,msg=>msg.error?fail(Error(msg.error.message)):ok(msg.result))
            socket.send(JSON.stringify({id,method,params})) })
    }
    async function evaluate(expression){
        const {result,exceptionDetails}=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true})
        if(exceptionDetails) throw Error(exceptionDetails.exception?.description || exceptionDetails.text)
        return result.value
    }
    await send('Debugger.enable')
    await send('Runtime.runIfWaitingForDebugger')
    const callFrameId=await firstLine
    const r=await send('Debugger.evaluateOnCallFrame',{callFrameId,expression:
        "process.argv=process.argv.filter(arg=>!/^--(inspect-brk|user-data-dir)=/.test(arg)); process.argv",returnByValue:true})
    console.log('Starting',r.result.value)
    await send('Debugger.resume')
    await send('Debugger.disable')
    const electron="process.getBuiltinModule('module').createRequire(process.execPath)('electron')"
    const state=await evaluate(`(async()=>{
        const {app}=${electron}
        await app.whenReady()
        return [process.versions.electron,app.isPackaged,app.getAppPath(),app.getPath('userData')]
    })()`)
    console.log('Electron, packaged, app path and user data',state)
    assert.equal(state[1],!source)
    assert.equal(fs.realpathSync(state[3]),fs.realpathSync(profile))
    if(process.env.EXPECT_VERSION) assert.equal(state[0],process.env.EXPECT_VERSION)
    const win=`${electron}.BrowserWindow.getAllWindows().find(w=>w.webContents.getURL().split('#')[0].endsWith('/index.html'))`
    async function until(fn,label){
        for(let i=0;i<200;i++){const value=await fn();if(value)return value;await delay(100)}
        throw Error('Timed out waiting for '+label)
    }
    await until(()=>evaluate(`!!(${win})`),'Viewer window')
    function page(fn,arg){
        const script='('+fn.toString()+')('+JSON.stringify(arg)+')'
        return evaluate(`${win}.webContents.executeJavaScript(${JSON.stringify(script)})`)
    }
    await until(()=>page(()=>!!(window.ig&&ig.isReady()&&ig.ribbons&&ig.data)),'ImageGrid')
    console.log('Ready',await page(()=>location.href))
    const dir=path.join(home,'Shooting Кадры')
    const result=await page(async dir=>{
        const fs=require('fs'), path=require('path'), sharp=require('sharp')
        fs.mkdirSync(dir)
        for(const color of ['red','blue','green']){
            const file=path.join(dir,color+' кадр.jpg')
            await sharp({create:{width:256,height:160,channels:3,background:color}}).jpeg().toFile(file)
            const {info}=await sharp(file).resize(32).png().toBuffer({resolveWithObject:true})
            if(info.width!==32||info.height!==20)throw Error('Incorrect resize')
        }
        await ig.loadImages(dir.replace(/\\/g,'/'))
        const gid=ig.data.order[1]
        ig.focusImage(gid)
        ig.data.tag('pick',gid)
        ig.images[gid].orientation=90
        const url=ig.images.getBestPreview(gid,undefined,true).url
        return {sharp:sharp.versions.sharp,vips:sharp.versions.vips,count:ig.data.order.length,
            gid, text:process.platform==='win32'?url.replace(/\//g,'\\'):url}
    },dir)
    console.log('Three JPEGs, resize, import and selection',result)
    assert.equal(result.count,3)
    if((process.env.GITHUB_ACTIONS==='true' && process.env.RUNNER_ENVIRONMENT==='github-hosted') || (process.platform==='linux' && process.env.DISPOSABLE_XVFB==='1')){
        await evaluate(`${win}.focus()`)
        await until(()=>page(()=>document.hasFocus()),'window focus')
        await page(()=>{ig.copy()})
        const image=await until(()=>evaluate(`(async()=>{
            const {clipboard,nativeImage}=${electron}
            if(await clipboard.readText()!==${JSON.stringify(result.text)})return null
            if(clipboard.readImage)return clipboard.readImage().getSize()
            const items=await clipboard.read()
            const item=items.find(item=>item.types.includes('image/png'))
            if(!item)return null
            const png=await item.getType('image/png')
            return nativeImage.createFromBuffer(Buffer.from(await png.arrayBuffer())).getSize()
        })()`),'native PNG and exact Unicode path')
        console.log('Native clipboard, matching path and rotated PNG',image)
        assert.deepEqual(image,{width:160,height:256})
    }
    const saved=await page(async({dir,gid})=>{
        await ig.saveIndex()
        ig.data.untag('pick',gid)
        await ig.loadIndex(dir.replace(/\\/g,'/'))
        return [ig.data.order.length,ig.data.tags.tags(gid).includes('pick'),ig.images[gid].path]
    },{dir,gid:result.gid})
    console.log('Saved and reopened',saved)
    assert.deepEqual(saved.slice(0,2),[3,true])
    assert.equal(path.basename(saved[2]),path.basename(result.text))
    await delay(800)
    await evaluate(`setImmediate(()=>${electron}.app.exit(0)); true`)
    socket.close()
}
run().catch(e=>{console.error(e);process.exitCode=1;child.kill('SIGKILL')}).finally(()=>clearTimeout(timer))
