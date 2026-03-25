import { useCallback, useState } from 'react'
import { check, type Update } from '@tauri-apps/plugin-updater'
import { relaunch } from '@tauri-apps/plugin-process'
import Modal from '@/components/update/Modal'
import Progress from '@/components/update/Progress'
import './update.css'

type VersionInfo = {
  update: boolean
  version: string
  newVersion?: string
}

const AppUpdate = () => {
  const [checking, setChecking] = useState(false)
  const [updateAvailable, setUpdateAvailable] = useState(false)
  const [versionInfo, setVersionInfo] = useState<VersionInfo>()
  const [updateError, setUpdateError] = useState<{ message: string }>()
  const [progressPercent, setProgressPercent] = useState(0)
  const [modalOpen, setModalOpen] = useState<boolean>(false)
  const [downloaded, setDownloaded] = useState(false)
  const [updateHandle, setUpdateHandle] = useState<Update | null>(null)

  const checkUpdate = async () => {
    setChecking(true)
    setUpdateError(undefined)
    setProgressPercent(0)

    try {
      const update = await check()

      if (update) {
        setVersionInfo({
          update: true,
          version: update.currentVersion,
          newVersion: update.version,
        })
        setUpdateAvailable(true)
        setUpdateHandle(update)
      } else {
        setVersionInfo({
          update: false,
          version: 'current',
        })
        setUpdateAvailable(false)
      }
    } catch (error) {
      setUpdateError({
        message: error instanceof Error ? error.message : String(error),
      })
      setUpdateAvailable(false)
    } finally {
      setChecking(false)
      setModalOpen(true)
    }
  }

  const startDownload = useCallback(async () => {
    if (!updateHandle) return

    try {
      let contentLength = 1;
      let downloadedBytes = 0;
      
      await updateHandle.downloadAndInstall((event) => {
        switch (event.event) {
          case 'Started':
            contentLength = event.data.contentLength || 1;
            downloadedBytes = 0;
            setProgressPercent(0)
            break
          case 'Progress': {
            downloadedBytes += event.data.chunkLength || 0;
            setProgressPercent(Math.min((downloadedBytes / contentLength) * 100, 99))
            break
          }
          case 'Finished':
            setProgressPercent(100)
            setDownloaded(true)
            break
        }
      })
    } catch (error) {
      setUpdateError({
        message: error instanceof Error ? error.message : String(error),
      })
    }
  }, [updateHandle])

  const installNow = useCallback(async () => {
    await relaunch()
  }, [])

  return (
    <>
      <Modal
        open={modalOpen}
        cancelText={downloaded ? 'Later' : 'Cancel'}
        okText={downloaded ? 'Install now' : updateAvailable ? 'Update' : undefined}
        onCancel={() => setModalOpen(false)}
        onOk={downloaded ? installNow : updateAvailable ? startDownload : undefined}
        footer={!updateAvailable && !updateError ? undefined : null}
      >
        <div className='modal-slot'>
          {updateError ? (
            <div>
              <p>Error downloading the latest version.</p>
              <p>{updateError.message}</p>
            </div>
          ) : updateAvailable ? (
            <div>
              <div>The last version is: v{versionInfo?.newVersion}</div>
              <div className='new-version__target'>
                v{versionInfo?.version} -&gt; v{versionInfo?.newVersion}
              </div>
              <div className='update__progress'>
                <div className='progress__title'>Update progress:</div>
                <div className='progress__bar'>
                  <Progress percent={progressPercent}></Progress>
                </div>
              </div>
            </div>
          ) : (
            <div className='can-not-available'>
              {JSON.stringify(versionInfo ?? {}, null, 2)}
            </div>
          )}
        </div>
      </Modal>
      <button disabled={checking} onClick={checkUpdate}>
        {checking ? 'Checking...' : 'Check update'}
      </button>
    </>
  )
}

export default AppUpdate
