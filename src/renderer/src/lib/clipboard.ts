import { getAPI, readableError } from './api'
import { toast } from '@/store/toast'

export async function copyToClipboard(text: string): Promise<boolean> {
  try {
    await getAPI().app.clipboardWrite(text)
    return true
  } catch (error) {
    toast.error(readableError(error))
    return false
  }
}
