// Use a disposable checkout of 1116387f with the pinned Viewer dependencies.
const path = require('node:path')
const { createRequire } = require('node:module')
const assert = require('node:assert/strict')
const viewer = path.resolve(process.argv[2])
const local = createRequire(path.join(viewer, 'package.json'))
const load = local('./cfg/requirejs')(local, viewer).requirejs
load.define('version', [], () => ({version: local('./package.json').version}))
const file = load('imagegrid/file')
for (const name of ['location','history','recover','tags','collections','filesystem']) load('features/'+name)
const { ImageGridFeatures } = load('features/core')
const root = path.resolve(process.argv[3] || path.join(__dirname, '../fixtures/classic31/Trip.ImageGrid backup'))
const dir = path.join(root,'.ImageGrid')
async function snapshot(date) {
    const raw = async p => Object.values(await file.loadIndex(p, false, date))[0]
    const main = await raw(dir)
    const views = {main:main.data}
    for (const id of Object.keys(main.collections)) {
        views[id] = (await raw(path.join(dir,'collections',id))).data
    }
    return {views,images:main.images,tags:main.tags.tags,marked:main.marked,bookmarks:main.bookmarked[0]}
}
async function check() {
    const out = {}
    for(const d of ['20261231080000','20261231080000101','20261231080000102']) out[d]=await snapshot(d)
    const ig=ImageGridFeatures.setup(['fs-writer','cache','changes','tags','collections','-ui'])
    ig.logger={push(){return this},emit(){}}
    await ig.loadIndex(root)
    assert.deepEqual(ig.data.order,['C','B','A','D','E'])
    assert.equal(ig.data.current,'E')
    assert.deepEqual(ig.data.tags.values('blue'),['B'])
    assert.deepEqual(ig.data.tags.values('marked'),['D'])
    assert.deepEqual(ig.data.tags.values('bookmark'),['E'])
    for(const title of ['Print','Web']){
        const c=ig.collections[title]
        await ig.collectionPathLoader(title,c)
        assert.deepEqual(c.data.order, out['20261231080000102'].views[c.gid].order)
    }
    process.stdout.write(JSON.stringify(out,null,2)+'\n')
}
check().catch(e=>{console.error(e);process.exitCode=1})
